/*
 * Minimal C runtime and POSIX file wrappers for capax arm64 user processes.
 *
 * Bootstrap contract for a child started by the native shell loader:
 *   cap 0: console/terminal output endpoint
 *   cap 1: console/terminal input endpoint
 *   cap 2: POSIX personality request endpoint
 *   cap 3: POSIX personality reply endpoint
 *
 * The POSIX personality service owns the file descriptor table and mediates
 * open/read/write/close over the native FS protocol. The application talks to
 * it with small message payloads; no filesystem capability is exposed to the
 * application.
 */
#include <dirent.h>
#include <fcntl.h>
#include <capax.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <time.h>
#include <signal.h>
#include <pthread.h>
#include <unistd.h>
#include <poll.h>
#include <stdlib.h>
#include <stdio.h>
#include <stdarg.h>
#include <errno.h>
#include <sys/select.h>
#include <sys/mman.h>
#include <sys/time.h>

struct message {
    unsigned int tag;
    unsigned int len;
    unsigned int words[14];
};

#define MSG_INPUT 2
#define MSG_POSIX_OPEN 54
#define MSG_POSIX_FD 55
#define MSG_POSIX_READ 56
#define MSG_POSIX_DATA 57
#define MSG_POSIX_WRITE 58
#define MSG_POSIX_CLOSE 59
#define MSG_POSIX_DONE 60
#define MSG_POSIX_CHDIR 61
#define MSG_POSIX_GETCWD 62
#define MSG_POSIX_MKDIR 63
#define MSG_POSIX_UNLINK 64
#define MSG_POSIX_RMDIR 65
#define MSG_POSIX_LIST 66
#define MSG_POSIX_NAME 67
#define MSG_POSIX_EXIT 68
#define MSG_POSIX_REGISTER 69
#define MSG_ARGV_CHUNK 70
#define MSG_ARGV_END 71
#define MSG_POSIX_NAME_PART 72
#define MSG_POSIX_PATH_PART 73
#define MSG_POSIX_DATA_PART 74
#define MSG_POSIX_SOCKET 90
#define MSG_POSIX_CONNECT 91
#define MSG_POSIX_SEND 92
#define MSG_POSIX_RECV 93
#define MSG_POSIX_BIND 94
#define MSG_POSIX_LISTEN 115
#define MSG_POSIX_ACCEPT 116
#define MSG_POSIX_POLL 117
#define MSG_POSIX_SOCKNAME 118
#define MSG_POSIX_SHUTDOWN 119
#define MSG_POSIX_STAT 120
#define MSG_POSIX_FSTAT 121
#define MSG_POSIX_STAT_RESULT 122
#define MSG_POSIX_DUP 123
#define MSG_POSIX_LSEEK 124
#define MSG_POSIX_RENAME 125
#define MSG_POSIX_RENAME_PART 126
#define MSG_POSIX_SENDTO 95
#define MSG_POSIX_RECVFROM 96
#define MSG_POSIX_DATA_FROM 97
#define MSG_POSIX_EXEC_RESET 114
#define MSG_POSIX_GETPID 98
#define MSG_POSIX_PID 99
#define MSG_POSIX_FORK_CHILD 100
#define MSG_POSIX_WAIT 101
#define MSG_POSIX_WAIT_RESULT 102
#define MSG_POSIX_REGISTER_PROCESS 103
#define MSG_POSIX_KILL 104
#define MSG_POSIX_SIGACTION 105
#define MSG_POSIX_SIGACTION_RESULT 106
#define MSG_POSIX_SIGPROCMASK 107
#define MSG_POSIX_SIGMASK_RESULT 108
#define MSG_POSIX_SIGNAL_ACTION 109
#define MSG_POSIX_SIGNAL_ACTION_RESULT 110
#define MSG_POSIX_DUP2 111
#define MSG_POSIX_STDIO_RESET 127
#define MSG_POSIX_PIPE 112
#define MSG_POSIX_PIPE_RESULT 113
#define AF_INET 2
#define CAP_ARGV 0x8005u
#define CAP_OUTPUT 0x8001u
#define CAP_INPUT 0x8002u
#define CAP_POSIX_REQUEST 0x8003u
#define CAP_POSIX_REPLY 0x8004u
static unsigned long posix_reply_handle = CAP_POSIX_REPLY;
static int posix_registered = 0;
static int posix_ids_known = 0;
static pid_t posix_pid_cache = 0;
static pid_t posix_ppid_cache = 0;
#define FAIL_ERRNO(code) do { errno = (code); return -1; } while (0)

#define CAPAX_NONBLOCK_FDS 16
static unsigned int posix_nonblock_flags[CAPAX_NONBLOCK_FDS];

static int posix_fd_nonblock(int fd) {
    if (fd < 3 || fd >= 3 + CAPAX_NONBLOCK_FDS) {
        return 0;
    }
    return posix_nonblock_flags[fd - 3] != 0;
}

static int posix_nonblock_ready(int fd, short events) {
    struct pollfd probe;
    probe.fd = fd;
    probe.events = events;
    probe.revents = 0;
    int ready = poll(&probe, 1, 0);
    if (ready < 0) {
        errno = EIO;
        return -1;
    }
    if (ready == 0) {
        errno = EAGAIN;
        return 0;
    }
    if ((probe.revents & (events | POLLERR | POLLHUP | POLLNVAL)) == 0) {
        errno = EAGAIN;
        return 0;
    }
    return 1;
}

static unsigned long posix_signal_mask = 0;
#define CAPAX_EVENT_CHILD_EXIT (1u << 31)
static int posix_sigchld_pending = 0;
static int posix_signal_active = 0;
static unsigned int posix_stdio_fd[3] = {0, 0, 0};
static int posix_stdio_known = 0;
static void capax_signal_dispatch(unsigned int bits);
#define MAX_PATH 255
#define MAX_INLINE_PATH 40
#define MAX_NAME_CHUNK 44
#define MAX_PATH_CHUNK 36
#define MAX_WRITE 40
#define MAX_READ 52
#define MAX_SOCKET_SEND 40
#define MAX_SOCKET_SENDTO 32
#define MAX_SOCKET_RECVFROM 44
#define SYSCALL_CLOCK 0x2e
#define SYSCALL_SLEEP_UNTIL 0x2f
#define SYSCALL_EXIT 0x02
#define SYSCALL_NOTIFICATION_CREATE 0x20
#define SYSCALL_NOTIFICATION_SIGNAL 0x21
#define SYSCALL_NOTIFICATION_WAIT 0x22

static inline long syscall3(unsigned long number, unsigned long arg0,
                            unsigned long arg1, unsigned long arg2) {
    register unsigned long x8 __asm__("x8") = number;
    register unsigned long x0 __asm__("x0") = arg0;
    register unsigned long x1 __asm__("x1") = arg1;
    register unsigned long x2 __asm__("x2") = arg2;
    __asm__ volatile("svc #0"
                     : "+r"(x0)
                     : "r"(x8), "r"(x1), "r"(x2)
                     : "memory");
    return (long)x0;
}

static inline long syscall4(unsigned long number, unsigned long arg0,
                            unsigned long arg1, unsigned long arg2,
                            unsigned long arg3) {
    register unsigned long x8 __asm__("x8") = number;
    register unsigned long x0 __asm__("x0") = arg0;
    register unsigned long x1 __asm__("x1") = arg1;
    register unsigned long x2 __asm__("x2") = arg2;
    register unsigned long x3 __asm__("x3") = arg3;
    __asm__ volatile("svc #0"
                     : "+r"(x0)
                     : "r"(x8), "r"(x1), "r"(x2), "r"(x3)
                     : "memory");
    return (long)x0;
}

static inline long syscall6(unsigned long number, unsigned long arg0,
                            unsigned long arg1, unsigned long arg2,
                            unsigned long arg3, unsigned long arg4,
                            unsigned long arg5) {
    register unsigned long x8 __asm__("x8") = number;
    register unsigned long x0 __asm__("x0") = arg0;
    register unsigned long x1 __asm__("x1") = arg1;
    register unsigned long x2 __asm__("x2") = arg2;
    register unsigned long x3 __asm__("x3") = arg3;
    register unsigned long x4 __asm__("x4") = arg4;
    register unsigned long x5 __asm__("x5") = arg5;
    __asm__ volatile("svc #0"
                     : "+r"(x0)
                     : "r"(x8), "r"(x1), "r"(x2), "r"(x3), "r"(x4), "r"(x5)
                     : "memory");
    return (long)x0;
}

static size_t string_length(const char *text) {
    size_t length = 0;
    while (text[length] != 0) {
        length++;
    }
    return length;
}

size_t strlen(const char *text) {
    return string_length(text);
}

int strcmp(const char *left, const char *right) {
    while (*left != 0 && *left == *right) {
        left++;
        right++;
    }
    return (int)((unsigned char)*left) - (int)((unsigned char)*right);
}

int strncmp(const char *left, const char *right, size_t count) {
    while (count > 0 && *left != 0 && *left == *right) {
        left++;
        right++;
        count--;
    }
    if (count == 0) {
        return 0;
    }
    return (int)((unsigned char)*left) - (int)((unsigned char)*right);
}

void *memcpy(void *destination, const void *source, size_t count) {
    unsigned char *to = (unsigned char *)destination;
    const unsigned char *from = (const unsigned char *)source;
    for (size_t i = 0; i < count; i++) {
        to[i] = from[i];
    }
    return destination;
}

void *memset(void *destination, int value, size_t count) {
    unsigned char *to = (unsigned char *)destination;
    for (size_t i = 0; i < count; i++) {
        to[i] = (unsigned char)value;
    }
    return destination;
}

int memcmp(const void *left, const void *right, size_t count) {
    const unsigned char *a = (const unsigned char *)left;
    const unsigned char *b = (const unsigned char *)right;
    for (size_t i = 0; i < count; i++) {
        if (a[i] != b[i]) {
            return (int)a[i] - (int)b[i];
        }
    }
    return 0;
}

void *memmove(void *destination, const void *source, size_t count) {
    unsigned char *to = (unsigned char *)destination;
    const unsigned char *from = (const unsigned char *)source;
    if ((unsigned long)to < (unsigned long)from) {
        for (size_t i = 0; i < count; i++) {
            to[i] = from[i];
        }
    } else if ((unsigned long)to > (unsigned long)from) {
        for (size_t i = count; i > 0; i--) {
            to[i - 1] = from[i - 1];
        }
    }
    return destination;
}

void *memchr(const void *memory, int value, size_t count) {
    const unsigned char *bytes = (const unsigned char *)memory;
    for (size_t i = 0; i < count; i++) {
        if (bytes[i] == (unsigned char)value) {
            return (void *)(bytes + i);
        }
    }
    return 0;
}

char *strcpy(char *destination, const char *source) {
    char *result = destination;
    while ((*destination++ = *source++) != 0) {
    }
    return result;
}

char *strncpy(char *destination, const char *source, size_t count) {
    size_t index = 0;
    while (index < count && source[index] != 0) {
        destination[index] = source[index];
        index++;
    }
    while (index < count) {
        destination[index] = 0;
        index++;
    }
    return destination;
}

char *strcat(char *destination, const char *source) {
    size_t length = string_length(destination);
    (void)strcpy(destination + length, source);
    return destination;
}

char *strncat(char *destination, const char *source, size_t count) {
    size_t length = string_length(destination);
    size_t index = 0;
    while (index < count && source[index] != 0) {
        destination[length + index] = source[index];
        index++;
    }
    destination[length + index] = 0;
    return destination;
}

char *strchr(const char *text, int character) {
    for (;;) {
        if (*text == (char)character) {
            return (char *)text;
        }
        if (*text == 0) {
            return 0;
        }
        text++;
    }
}

char *strrchr(const char *text, int character) {
    const char *last = 0;
    for (;;) {
        if (*text == (char)character) {
            last = text;
        }
        if (*text == 0) {
            return (char *)last;
        }
        text++;
    }
}

char *strstr(const char *text, const char *pattern) {
    size_t length = string_length(pattern);
    if (length == 0) {
        return (char *)text;
    }
    for (; *text != 0; text++) {
        if (strncmp(text, pattern, length) == 0) {
            return (char *)text;
        }
    }
    return 0;
}

char *strdup(const char *text) {
    size_t length = string_length(text);
    char *copy = (char *)malloc(length + 1);
    if (copy == 0) {
        return 0;
    }
    (void)memcpy(copy, text, length + 1);
    return copy;
}

static long endpoint_send_blocking(unsigned long handle, struct message *msg) {
    long result;
    do {
        result = syscall3(0x13, handle, (unsigned long)msg, 1);
    } while (result == -8);
    return result;
}

static long endpoint_recv_blocking(unsigned long handle, struct message *msg) {
    long result;
    do {
        result = syscall3(0x14, handle, (unsigned long)msg, 1);
    } while (result == -8);
    return result;
}

static long endpoint_send_cap_blocking(unsigned long handle, struct message *msg,
                                       unsigned long cap) {
    long result;
    do {
        result = syscall4(0x1b, handle, (unsigned long)msg, cap, 1);
    } while (result == -8);
    return result;
}

static pid_t native_getpid(void) {
    long value = capax_getpid();
    return value > 0 ? (pid_t)value : -1;
}

static pid_t native_getppid(void) {
    long value = capax_getppid();
    return value > 0 ? (pid_t)value : -1;
}

static void fill_client_ids(struct message *msg) {
    msg->words[12] = (unsigned int)native_getpid();
    msg->words[13] = (unsigned int)native_getppid();
}

static int ensure_posix_client(void) {
    if (posix_registered) {
        return 0;
    }
    long endpoint = syscall3(0x10, 0, 0, 0);
    if (endpoint < 0) {
        return -1;
    }
    long transferred = syscall3(0x11, (unsigned long)endpoint,
                                (unsigned long)(16 | 32 | 256 | 512), 0);
    if (transferred < 0) {
        capax_release(endpoint);
        return -1;
    }
    struct message request;
    request.tag = MSG_POSIX_REGISTER;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    long result = endpoint_send_cap_blocking(CAP_POSIX_REQUEST, &request,
                                             (unsigned long)transferred);
    if (result < 0) {
        capax_release(transferred);
        capax_release(endpoint);
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking((unsigned long)endpoint, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        capax_release(endpoint);
        return -1;
    }
    unsigned long initial_mask = reply.words[1];
    posix_stdio_fd[0] = reply.words[2];
    posix_stdio_fd[1] = reply.words[3];
    posix_stdio_fd[2] = reply.words[4];
    posix_reply_handle = (unsigned long)endpoint;
    long self_handle = capax_process_self();
    if (self_handle < 0) {
        capax_release(endpoint);
        return -1;
    }
    struct message process_request;
    process_request.tag = MSG_POSIX_REGISTER_PROCESS;
    process_request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        process_request.words[i] = 0;
    }
    fill_client_ids(&process_request);
    if (endpoint_send_cap_blocking(CAP_POSIX_REQUEST, &process_request,
                                   (unsigned long)self_handle) < 0) {
        capax_release(self_handle);
        capax_release(endpoint);
        return -1;
    }
    struct message process_reply;
    if (endpoint_recv_blocking((unsigned long)endpoint, &process_reply) < 0 ||
        process_reply.tag != MSG_POSIX_DONE || process_reply.words[0] != 0) {
        capax_release(endpoint);
        return -1;
    }
    posix_signal_mask = initial_mask & 0x7fffffffu;
    posix_stdio_known = 1;
    posix_registered = 1;
    capax_upcall_arm((unsigned long)capax_signal_dispatch,
                     (unsigned long)capax_upcall_return, posix_signal_mask);
    return 0;
}

static int fetch_posix_ids(void) {
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_GETPID;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_PID) {
        return -1;
    }
    posix_pid_cache = (pid_t)reply.words[0];
    posix_ppid_cache = (pid_t)reply.words[1];
    posix_ids_known = 1;
    return 0;
}

static ssize_t console_write(const void *buffer, size_t count) {
    const unsigned char *bytes = (const unsigned char *)buffer;
    size_t done = 0;
    while (done < count) {
        size_t chunk = count - done;
        if (chunk > 52) {
            chunk = 52;
        }
        struct message msg;
        msg.tag = 1; /* MSG_OUTPUT */
        msg.len = 1 + (unsigned int)((chunk + 3) / 4);
        for (unsigned int i = 0; i < 14; i++) {
            msg.words[i] = 0;
        }
        msg.words[0] = (unsigned int)chunk;
        for (size_t i = 0; i < chunk; i++) {
            msg.words[1 + i / 4] |=
                ((unsigned int)bytes[done + i]) << ((i % 4) * 8);
        }
        if (endpoint_send_blocking(CAP_OUTPUT, &msg) < 0) {
            return -1;
        }
        done += chunk;
    }
    return (ssize_t)done;
}

static ssize_t console_read(void *buffer, size_t count) {
    size_t received = 0;
    while (received < count) {
        struct message msg;
        if (endpoint_recv_blocking(CAP_INPUT, &msg) < 0) {
            return received > 0 ? (ssize_t)received : -1;
        }
        if (msg.tag != MSG_INPUT) {
            continue;
        }
        unsigned char byte = (unsigned char)(msg.words[0] & 0xff);
        ((unsigned char *)buffer)[received++] = byte;
        if (byte == '\n' || byte == '\r') {
            break;
        }
    }
    return (ssize_t)received;
}

static int stage_path(const char *path, size_t length) {
    if (path == 0 || length == 0 || length > MAX_PATH) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    size_t offset = 0;
    while (offset < length) {
        size_t chunk = length - offset;
        if (chunk > MAX_PATH_CHUNK) {
            chunk = MAX_PATH_CHUNK;
        }
        struct message request;
        request.tag = MSG_POSIX_PATH_PART;
        request.len = 3 + (unsigned int)((chunk + 3) / 4);
        for (unsigned int i = 0; i < 14; i++) {
            request.words[i] = 0;
        }
        request.words[0] = (unsigned int)length;
        request.words[1] = (unsigned int)offset;
        request.words[2] = (unsigned int)chunk;
        for (size_t i = 0; i < chunk; i++) {
            request.words[3 + i / 4] |=
                ((unsigned int)(unsigned char)path[offset + i]) << ((i % 4) * 8);
        }
        fill_client_ids(&request);
        if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
            return -1;
        }
        offset += chunk;
    }
    return 0;
}

static int stage_rename_path(unsigned int which, const char *path, size_t length) {
    if (path == 0 || length == 0 || length > MAX_PATH) {
        return -1;
    }
    size_t offset = 0;
    while (offset < length) {
        size_t chunk = length - offset;
        if (chunk > 32) {
            chunk = 32;
        }
        struct message request;
        request.tag = MSG_POSIX_RENAME_PART;
        request.len = 4 + (unsigned int)((chunk + 3) / 4);
        for (unsigned int i = 0; i < 14; i++) {
            request.words[i] = 0;
        }
        request.words[0] = which;
        request.words[1] = (unsigned int)length;
        request.words[2] = (unsigned int)offset;
        request.words[3] = (unsigned int)chunk;
        for (size_t i = 0; i < chunk; i++) {
            request.words[4 + i / 4] |=
                ((unsigned int)(unsigned char)path[offset + i]) << ((i % 4) * 8);
        }
        fill_client_ids(&request);
        if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
            return -1;
        }
        offset += chunk;
    }
    return 0;
}

static int send_path_done(unsigned int tag, const char *path) {
    size_t length = string_length(path);
    if (length == 0 || length > MAX_PATH) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    int staged = length > MAX_INLINE_PATH;
    if (staged && stage_path(path, length) != 0) {
        return -1;
    }
    struct message request;
    request.tag = tag;
    request.len = staged ? 1 : 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = staged ? 0 : (unsigned int)length;
    request.words[1] = 0;
    if (!staged) {
        for (size_t i = 0; i < length; i++) {
            request.words[2 + i / 4] |=
                ((unsigned int)(unsigned char)path[i]) << ((i % 4) * 8);
        }
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

int chdir(const char *path) {
    return send_path_done(MSG_POSIX_CHDIR, path);
}

char *getcwd(char *buffer, size_t size) {
    if (buffer == 0 || size == 0) {
        return 0;
    }
    if (ensure_posix_client() != 0) {
        return 0;
    }
    struct message request;
    request.tag = MSG_POSIX_GETCWD;
    request.len = 0;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return 0;
    }
    char pending[MAX_PATH + 1];
    size_t total = 0;
    int complete = 0;
    while (!complete) {
        struct message reply;
        if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
            return 0;
        }
        if (reply.tag == MSG_POSIX_DATA) {
            size_t length = reply.words[0];
            if (length > MAX_PATH) {
                return 0;
            }
            for (size_t i = 0; i < length; i++) {
                pending[i] = (char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
            }
            total = length;
            complete = 1;
        } else if (reply.tag == MSG_POSIX_DATA_PART) {
            size_t length = reply.words[0];
            size_t offset = reply.words[1];
            size_t chunk = reply.words[2];
            if (length > MAX_PATH || chunk == 0 || chunk > MAX_NAME_CHUNK ||
                offset + chunk > length) {
                return 0;
            }
            for (size_t i = 0; i < chunk; i++) {
                pending[offset + i] =
                    (char)((reply.words[3 + i / 4] >> ((i % 4) * 8)) & 0xff);
            }
            if (offset + chunk == length) {
                total = length;
                complete = 1;
            }
        } else {
            return 0;
        }
    }
    if (total >= size) {
        return 0;
    }
    for (size_t i = 0; i < total; i++) {
        buffer[i] = pending[i];
    }
    buffer[total] = 0;
    return buffer;
}

int mkdir(const char *path, mode_t mode) {
    (void)mode;
    return send_path_done(MSG_POSIX_MKDIR, path);
}

int unlink(const char *path) {
    return send_path_done(MSG_POSIX_UNLINK, path);
}

int rmdir(const char *path) {
    return send_path_done(MSG_POSIX_RMDIR, path);
}

int rename(const char *old_path, const char *new_path) {
    if (old_path == 0 || new_path == 0) {
        FAIL_ERRNO(EINVAL);
    }
    size_t old_length = string_length(old_path);
    size_t new_length = string_length(new_path);
    if (old_length == 0 || new_length == 0 || old_length > MAX_PATH ||
        new_length > MAX_PATH) {
        FAIL_ERRNO(EINVAL);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    if (stage_rename_path(0, old_path, old_length) != 0 ||
        stage_rename_path(1, new_path, new_length) != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_RENAME;
    request.len = 0;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        FAIL_ERRNO(EEXIST);
    }
    return 0;
}

int open(const char *path, int flags) {
    if (path == 0) {
        FAIL_ERRNO(EINVAL);
    }
    size_t length = string_length(path);
    if (length == 0 || length > MAX_PATH) {
        FAIL_ERRNO(EINVAL);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    int staged = length > MAX_INLINE_PATH;
    if (staged && stage_path(path, length) != 0) {
        FAIL_ERRNO(ENOMEM);
    }
    struct message request;
    request.tag = MSG_POSIX_OPEN;
    request.len = staged ? 2 : 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = staged ? 0 : (unsigned int)length;
    request.words[1] = (unsigned int)flags;
    if (!staged) {
        for (size_t i = 0; i < length; i++) {
            request.words[2 + i / 4] |=
                ((unsigned int)(unsigned char)path[i]) << ((i % 4) * 8);
        }
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_FD || reply.words[0] != 0) {
        FAIL_ERRNO(ENOENT);
    }
    return (int)reply.words[1];
}


in_port_t htons(in_port_t value) {
    return (in_port_t)((value << 8) | (value >> 8));
}

in_port_t ntohs(in_port_t value) {
    return htons(value);
}

in_addr_t htonl(in_addr_t value) {
    return (in_addr_t)((value << 24) | ((value & 0x0000ff00u) << 8) |
                       ((value >> 8) & 0x0000ff00u) | (value >> 24));
}

in_addr_t ntohl(in_addr_t value) {
    return htonl(value);
}

in_addr_t inet_addr(const char *text) {
    unsigned int parts[4] = {0, 0, 0, 0};
    unsigned int part = 0;
    while (part < 4) {
        if (text == 0 || *text < '0' || *text > '9') {
            return INADDR_NONE;
        }
        unsigned int value = 0;
        while (*text >= '0' && *text <= '9') {
            value = value * 10u + (unsigned int)(*text - '0');
            if (value > 255u) {
                return INADDR_NONE;
            }
            text++;
        }
        parts[part++] = value;
        if (part < 4) {
            if (*text != '.') {
                return INADDR_NONE;
            }
            text++;
        }
    }
    if (*text != 0) {
        return INADDR_NONE;
    }
    return htonl((parts[0] << 24) | (parts[1] << 16) | (parts[2] << 8) | parts[3]);
}

int fcntl(int fd, int command, ...) {
    if (fd < 3) {
        FAIL_ERRNO(EBADF);
    }
    if (command == F_GETFL) {
        if (fd >= 3 + CAPAX_NONBLOCK_FDS) {
            FAIL_ERRNO(EBADF);
        }
        return posix_nonblock_flags[fd - 3] != 0 ? O_NONBLOCK : 0;
    }
    if (command == F_SETFL) {
        va_list arguments;
        va_start(arguments, command);
        int flags = va_arg(arguments, int);
        va_end(arguments);
        if (fd >= 3 + CAPAX_NONBLOCK_FDS) {
            FAIL_ERRNO(EBADF);
        }
        posix_nonblock_flags[fd - 3] = ((unsigned int)flags & O_NONBLOCK) != 0;
        return 0;
    }
    FAIL_ERRNO(EINVAL);
}

int socket(int domain, int type, int protocol) {
    if (domain != AF_INET || (type != SOCK_STREAM && type != SOCK_DGRAM)) {
        FAIL_ERRNO(EINVAL);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_SOCKET;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)type;
    request.words[1] = (unsigned int)protocol;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_FD || reply.words[0] != 0) {
        FAIL_ERRNO(EMFILE);
    }
    return (int)reply.words[1];
}

int bind(int fd, const struct sockaddr *address, socklen_t length) {
    if (fd < 3 || address == 0 || length < sizeof(struct sockaddr_in)) {
        return -1;
    }
    const struct sockaddr_in *inet = (const struct sockaddr_in *)address;
    if (inet->sin_family != AF_INET) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_BIND;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)ntohs(inet->sin_port);
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

static int socket_name(int fd, int want_peer, struct sockaddr *address,
                       socklen_t *length) {
    if (fd < 3 || address == 0 || length == 0 ||
        *length < sizeof(struct sockaddr_in)) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_SOCKNAME;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)want_peer;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    struct sockaddr_in *inet = (struct sockaddr_in *)address;
    for (unsigned int i = 0; i < sizeof(*inet); i++) {
        ((unsigned char *)inet)[i] = 0;
    }
    inet->sin_family = AF_INET;
    inet->sin_port = htons((unsigned short)reply.words[2]);
    inet->sin_addr.s_addr = htonl(reply.words[1]);
    *length = sizeof(struct sockaddr_in);
    return 0;
}

int getpeername(int fd, struct sockaddr *address, socklen_t *length) {
    return socket_name(fd, 1, address, length);
}

int getsockname(int fd, struct sockaddr *address, socklen_t *length) {
    return socket_name(fd, 0, address, length);
}

int select(int nfds, fd_set *readfds, fd_set *writefds, fd_set *exceptfds,
           struct timeval *timeout) {
    if (nfds < 0 || nfds > FD_SETSIZE) {
        return -1;
    }
    struct pollfd pollfds[FD_SETSIZE];
    for (int fd = 0; fd < nfds; fd++) {
        short events = 0;
        if (readfds != 0 && FD_ISSET(fd, readfds)) {
            events |= POLLIN;
        }
        if (writefds != 0 && FD_ISSET(fd, writefds)) {
            events |= POLLOUT;
        }
        if (exceptfds != 0 && FD_ISSET(fd, exceptfds)) {
            events |= POLLERR;
        }
        pollfds[fd].fd = events == 0 ? -1 : fd;
        pollfds[fd].events = events;
        pollfds[fd].revents = 0;
    }
    int timeout_ms = -1;
    if (timeout != 0) {
        if (timeout->tv_sec < 0 || timeout->tv_usec < 0) {
            return -1;
        }
        unsigned long long total = (unsigned long long)timeout->tv_sec * 1000ULL +
                                   ((unsigned long long)timeout->tv_usec + 999ULL) / 1000ULL;
        timeout_ms = total > 2147483647ULL ? 2147483647 : (int)total;
    }
    int result = poll(pollfds, (nfds_t)nfds, timeout_ms);
    if (result < 0) {
        return -1;
    }
    if (readfds != 0) {
        FD_ZERO(readfds);
    }
    if (writefds != 0) {
        FD_ZERO(writefds);
    }
    if (exceptfds != 0) {
        FD_ZERO(exceptfds);
    }
    int ready = 0;
    for (int fd = 0; fd < nfds; fd++) {
        short revents = pollfds[fd].revents;
        if (revents & POLLNVAL) {
            return -1;
        }
        int is_ready = 0;
        if (readfds != 0 && (revents & (POLLIN | POLLHUP | POLLERR)) != 0) {
            FD_SET(fd, readfds);
            is_ready = 1;
        }
        if (writefds != 0 && (revents & POLLOUT) != 0) {
            FD_SET(fd, writefds);
            is_ready = 1;
        }
        if (exceptfds != 0 && (revents & (POLLERR | POLLHUP)) != 0) {
            FD_SET(fd, exceptfds);
            is_ready = 1;
        }
        if (is_ready) {
            ready++;
        }
    }
    return ready;
}

int poll(struct pollfd *fds, nfds_t nfds, int timeout) {
    if (fds == 0 || nfds == 0) {
        if (timeout > 0) {
            usleep((unsigned long)timeout * 1000UL);
        }
        return 0;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct timespec start;
    (void)clock_gettime(CLOCK_MONOTONIC, &start);
    for (;;) {
        int ready = 0;
        for (nfds_t i = 0; i < nfds; i++) {
            fds[i].revents = 0;
            if (fds[i].fd < 0) {
                continue;
            }
            struct message request;
            request.tag = MSG_POSIX_POLL;
            request.len = 2;
            for (unsigned int word = 0; word < 14; word++) {
                request.words[word] = 0;
            }
            request.words[0] = (unsigned int)fds[i].fd;
            request.words[1] = (unsigned int)(unsigned short)fds[i].events;
            fill_client_ids(&request);
            if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
                return -1;
            }
            struct message reply;
            if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
                return -1;
            }
            if (reply.tag == MSG_POSIX_DONE && reply.words[0] == 0) {
                fds[i].revents = (short)(reply.words[1] & 0xffffu);
                if (fds[i].revents != 0) {
                    ready++;
                }
            } else {
                fds[i].revents = POLLNVAL;
                ready++;
            }
        }
        if (ready > 0) {
            return ready;
        }
        if (timeout == 0) {
            return 0;
        }
        if (timeout > 0) {
            struct timespec now;
            (void)clock_gettime(CLOCK_MONOTONIC, &now);
            long elapsed = (long)(now.tv_sec - start.tv_sec) * 1000L +
                           (long)(now.tv_nsec - start.tv_nsec) / 1000000L;
            if (elapsed >= (long)timeout) {
                return 0;
            }
        }
        usleep(1000);
    }
}

static int fill_stat_result(struct message *reply, struct stat *buffer) {
    if (reply->tag != MSG_POSIX_STAT_RESULT || reply->words[0] != 0) {
        return -1;
    }
    if (buffer == 0) {
        return -1;
    }
    buffer->st_mode = reply->words[1];
    buffer->st_size = reply->words[2];
    buffer->st_dev = 0;
    buffer->st_ino = 0;
    buffer->st_nlink = 1;
    buffer->st_uid = 0;
    buffer->st_gid = 0;
    buffer->st_blksize = 512;
    buffer->st_blocks = 0;
    return 0;
}

int stat(const char *path, struct stat *buffer) {
    if (path == 0 || buffer == 0) {
        FAIL_ERRNO(EINVAL);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    size_t length = string_length(path);
    if (length == 0 || length > MAX_PATH) {
        FAIL_ERRNO(EINVAL);
    }
    int staged = length > MAX_INLINE_PATH;
    if (staged && stage_path(path, length) != 0) {
        FAIL_ERRNO(ENOMEM);
    }
    struct message request;
    request.tag = MSG_POSIX_STAT;
    request.len = staged ? 2 : 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = staged ? 0 : (unsigned int)length;
    if (!staged) {
        for (size_t i = 0; i < length; i++) {
            request.words[2 + i / 4] |= ((unsigned int)(unsigned char)path[i]) << ((i % 4) * 8);
        }
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (fill_stat_result(&reply, buffer) != 0) {
        FAIL_ERRNO(ENOENT);
    }
    return 0;
}

int lstat(const char *path, struct stat *buffer) {
    return stat(path, buffer);
}

int fstat(int fd, struct stat *buffer) {
    if (fd < 3 || buffer == 0) {
        FAIL_ERRNO(EBADF);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_FSTAT;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)fd;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (fill_stat_result(&reply, buffer) != 0) {
        FAIL_ERRNO(EBADF);
    }
    return 0;
}

#define CAPAX_BRK_PAGES 64
static unsigned char *capax_brk_base = 0;
static size_t capax_brk_size = 0;
static size_t capax_brk_offset = 0;
static volatile int capax_brk_lock = 0;

static void capax_brk_lock_acquire(void) {
    while (__atomic_test_and_set(&capax_brk_lock, __ATOMIC_ACQUIRE)) {
    }
}

static void capax_brk_lock_release(void) {
    __atomic_clear(&capax_brk_lock, __ATOMIC_RELEASE);
}

int brk(void *address) {
    capax_brk_lock_acquire();
    if (capax_brk_base == 0) {
        capax_brk_base = (unsigned char *)mmap(
            0, CAPAX_BRK_PAGES * 4096UL, PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (capax_brk_base == MAP_FAILED) {
            capax_brk_base = 0;
            capax_brk_lock_release();
            errno = ENOMEM;
            return -1;
        }
        capax_brk_size = CAPAX_BRK_PAGES * 4096UL;
        capax_brk_offset = 0;
    }
    unsigned long base = (unsigned long)capax_brk_base;
    unsigned long target = (unsigned long)address;
    if (target < base || target > base + capax_brk_size) {
        capax_brk_lock_release();
        errno = ENOMEM;
        return -1;
    }
    capax_brk_offset = (size_t)(target - base);
    capax_brk_lock_release();
    return 0;
}

void *sbrk(long increment) {
    capax_brk_lock_acquire();
    if (capax_brk_base == 0) {
        capax_brk_base = (unsigned char *)mmap(
            0, CAPAX_BRK_PAGES * 4096UL, PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (capax_brk_base == MAP_FAILED) {
            capax_brk_base = 0;
            capax_brk_lock_release();
            errno = ENOMEM;
            return (void *)-1;
        }
        capax_brk_size = CAPAX_BRK_PAGES * 4096UL;
        capax_brk_offset = 0;
    }
    long old_offset = (long)capax_brk_offset;
    long new_offset = old_offset + increment;
    if (new_offset < 0 || (unsigned long)new_offset > (unsigned long)capax_brk_size) {
        capax_brk_lock_release();
        errno = ENOMEM;
        return (void *)-1;
    }
    capax_brk_offset = (size_t)new_offset;
    unsigned char *old_break = capax_brk_base + old_offset;
    capax_brk_lock_release();
    return (void *)old_break;
}

void *mmap(void *address, size_t length, int protection, int flags,
           int fd, off_t offset) {
    if (length == 0) {
        errno = EINVAL;
        return MAP_FAILED;
    }
    if (address != 0 || fd != -1 || offset != 0 ||
        (flags & MAP_PRIVATE) == 0 || (flags & MAP_ANONYMOUS) == 0 ||
        (protection & ~(PROT_READ | PROT_WRITE)) != 0) {
        errno = ENOSYS;
        return MAP_FAILED;
    }
    size_t pages = (length + 4095UL) / 4096UL;
    if (pages == 0 || pages > 256) {
        errno = ENOMEM;
        return MAP_FAILED;
    }
    long result = syscall3(0x3a, (unsigned long)pages, 0, 0);
    if (result < 0) {
        errno = ENOMEM;
        return MAP_FAILED;
    }
    return (void *)result;
}

int munmap(void *address, size_t length) {
    if (address == 0 || length == 0 ||
        ((unsigned long)address & 4095UL) != 0) {
        errno = EINVAL;
        return -1;
    }
    size_t pages = (length + 4095UL) / 4096UL;
    if (pages == 0 || pages > 256) {
        errno = EINVAL;
        return -1;
    }
    long result = syscall3(0x3b, (unsigned long)address, (unsigned long)pages, 0);
    if (result < 0) {
        errno = EINVAL;
        return -1;
    }
    return 0;
}

int mprotect(void *address, size_t length, int protection) {
    if (address == 0 || length == 0 ||
        ((unsigned long)address & 4095UL) != 0 ||
        (protection & ~(PROT_READ | PROT_WRITE)) != 0) {
        errno = EINVAL;
        return -1;
    }
    size_t pages = (length + 4095UL) / 4096UL;
    if (pages == 0 || pages > 256) {
        errno = EINVAL;
        return -1;
    }
    long result = syscall3(0x3c, (unsigned long)address, (unsigned long)pages,
                           (protection & PROT_WRITE) != 0 ? 1 : 0);
    if (result < 0) {
        errno = EINVAL;
        return -1;
    }
    return 0;
}

off_t lseek(int fd, off_t offset, int whence) {
    if (fd < 3) {
        FAIL_ERRNO(EBADF);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_LSEEK;
    request.len = 3;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)(int)offset;
    request.words[2] = (unsigned int)whence;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        FAIL_ERRNO(ESPIPE);
    }
    return (off_t)reply.words[1];
}

int shutdown(int fd, int how) {
    if (fd < 3 || how < 0 || how > 2) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_SHUTDOWN;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)how;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

int listen(int fd, int backlog) {
    if (fd < 3) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_LISTEN;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)backlog;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

int accept(int fd, struct sockaddr *address, socklen_t *length) {
    if (fd < 3) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    for (;;) {
        struct message request;
        request.tag = MSG_POSIX_ACCEPT;
        request.len = 1;
        for (unsigned int i = 0; i < 14; i++) {
            request.words[i] = 0;
        }
        request.words[0] = (unsigned int)fd;
        fill_client_ids(&request);
        if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
            return -1;
        }
        struct message reply;
        if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
            return -1;
        }
        if (reply.tag == MSG_POSIX_FD && reply.words[0] == 0) {
            if (address != 0 && length != 0 &&
                *length >= sizeof(struct sockaddr_in)) {
                struct sockaddr_in *inet = (struct sockaddr_in *)address;
                for (unsigned int i = 0; i < sizeof(*inet); i++) {
                    ((unsigned char *)inet)[i] = 0;
                }
                inet->sin_family = AF_INET;
                inet->sin_port = htons((unsigned short)reply.words[3]);
                inet->sin_addr.s_addr = htonl(reply.words[2]);
                *length = sizeof(struct sockaddr_in);
            }
            return (int)reply.words[1];
        }
        if (reply.tag == MSG_POSIX_DONE && reply.words[0] == 2) {
            if (posix_fd_nonblock(fd)) {
                FAIL_ERRNO(EAGAIN);
            }
            usleep(1000);
            continue;
        }
        return -1;
    }
}

int connect(int fd, const struct sockaddr *address, socklen_t length) {
    if (fd < 3 || address == 0 || length < sizeof(struct sockaddr_in)) {
        return -1;
    }
    const struct sockaddr_in *inet = (const struct sockaddr_in *)address;
    if (inet->sin_family != AF_INET) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_CONNECT;
    request.len = 3;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)ntohl(inet->sin_addr.s_addr);
    request.words[2] = (unsigned int)ntohs(inet->sin_port);
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

ssize_t send(int fd, const void *buffer, size_t length, int flags) {
    if (fd < 3 || buffer == 0) {
        return -1;
    }
    if (posix_fd_nonblock(fd)) {
        int ready = posix_nonblock_ready(fd, POLLOUT);
        if (ready <= 0) {
            return -1;
        }
    }
    if (length > MAX_SOCKET_SEND) {
        length = MAX_SOCKET_SEND;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_SEND;
    request.len = 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)length;
    for (size_t i = 0; i < length; i++) {
        request.words[2 + i / 4] |=
            ((unsigned int)((const unsigned char *)buffer)[i]) << ((i % 4) * 8);
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        errno = EPIPE;
        if ((flags & MSG_NOSIGNAL) == 0) {
            (void)raise(SIGPIPE);
        }
        return -1;
    }
    return (ssize_t)length;
}

ssize_t sendto(int fd, const void *buffer, size_t length, int flags,
               const struct sockaddr *address, socklen_t address_length) {
    (void)flags;
    if (fd < 3 || buffer == 0 || address == 0 ||
        address_length < sizeof(struct sockaddr_in)) {
        return -1;
    }
    if (posix_fd_nonblock(fd)) {
        int ready = posix_nonblock_ready(fd, POLLOUT);
        if (ready <= 0) {
            return -1;
        }
    }
    const struct sockaddr_in *inet = (const struct sockaddr_in *)address;
    if (inet->sin_family != AF_INET) {
        return -1;
    }
    if (length > MAX_SOCKET_SENDTO) {
        length = MAX_SOCKET_SENDTO;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_SENDTO;
    request.len = 4 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)ntohl(inet->sin_addr.s_addr);
    request.words[2] = (unsigned int)ntohs(inet->sin_port);
    request.words[3] = (unsigned int)length;
    for (size_t i = 0; i < length; i++) {
        request.words[4 + i / 4] |=
            ((unsigned int)((const unsigned char *)buffer)[i]) << ((i % 4) * 8);
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return (ssize_t)length;
}

ssize_t recvfrom(int fd, void *buffer, size_t length, int flags,
                 struct sockaddr *address, socklen_t *address_length) {
    (void)flags;
    if (fd < 3 || buffer == 0) {
        return -1;
    }
    if (posix_fd_nonblock(fd)) {
        int ready = posix_nonblock_ready(fd, POLLIN);
        if (ready <= 0) {
            return -1;
        }
    }
    if (length > MAX_SOCKET_RECVFROM) {
        length = MAX_SOCKET_RECVFROM;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_RECVFROM;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)length;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DATA_FROM) {
        return -1;
    }
    size_t received = reply.words[0];
    if (received > length) {
        return -1;
    }
    for (size_t i = 0; i < received; i++) {
        ((unsigned char *)buffer)[i] =
            (unsigned char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
    }
    if (address != 0 && address_length != 0 &&
        *address_length >= sizeof(struct sockaddr_in)) {
        struct sockaddr_in *inet = (struct sockaddr_in *)address;
        for (unsigned int i = 0; i < sizeof(*inet); i++) {
            ((unsigned char *)inet)[i] = 0;
        }
        inet->sin_family = AF_INET;
        inet->sin_port = htons((in_port_t)reply.words[13]);
        inet->sin_addr.s_addr = htonl(reply.words[12]);
        *address_length = sizeof(struct sockaddr_in);
    }
    return (ssize_t)received;
}

ssize_t recv(int fd, void *buffer, size_t length, int flags) {
    (void)flags;
    if (fd < 3 || buffer == 0) {
        return -1;
    }
    if (posix_fd_nonblock(fd)) {
        int ready = posix_nonblock_ready(fd, POLLIN);
        if (ready <= 0) {
            return -1;
        }
    }
    if (length == 0) {
        return 0;
    }
    if (length > MAX_READ) {
        length = MAX_READ;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_RECV;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)length;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DATA) {
        return -1;
    }
    size_t received = reply.words[0];
    if (received > length) {
        received = length;
    }
    for (size_t i = 0; i < received; i++) {
        ((unsigned char *)buffer)[i] =
            (unsigned char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
    }
    return (ssize_t)received;
}


static long clock_ticks(void) {
    return syscall3(SYSCALL_CLOCK, 0, 0, 0);
}

static long sleep_until_ticks(long deadline) {
    for (;;) {
        long now = clock_ticks();
        if (now < 0) {
            return -1;
        }
        if (now >= deadline) {
            return 0;
        }
        long result = syscall3(SYSCALL_SLEEP_UNTIL, (unsigned long)deadline, 0, 0);
        if (result == -8) {
            continue;
        }
        if (result < 0) {
            return -1;
        }
        return 0;
    }
}

int clock_gettime(clockid_t clock_id, struct timespec *time) {
    if (time == 0 || (clock_id != CLOCK_MONOTONIC && clock_id != CLOCK_REALTIME)) {
        return -1;
    }
    long ticks = clock_ticks();
    if (ticks < 0) {
        return -1;
    }
    time->tv_sec = (time_t)(ticks / 100);
    time->tv_nsec = (long)((ticks % 100) * 10000000L);
    return 0;
}

int nanosleep(const struct timespec *request, struct timespec *remaining) {
    if (request == 0 || request->tv_sec < 0 || request->tv_nsec < 0 ||
        request->tv_nsec >= 1000000000L) {
        return -1;
    }
    if (remaining != 0) {
        remaining->tv_sec = 0;
        remaining->tv_nsec = 0;
    }
    long ticks = (long)request->tv_sec * 100L +
                 (request->tv_nsec + 9999999L) / 10000000L;
    if (ticks <= 0) {
        return 0;
    }
    long now = clock_ticks();
    if (now < 0) {
        return -1;
    }
    return sleep_until_ticks(now + ticks);
}

unsigned int sleep(unsigned int seconds) {
    struct timespec request;
    request.tv_sec = (time_t)seconds;
    request.tv_nsec = 0;
    if (nanosleep(&request, 0) != 0) {
        return seconds;
    }
    return 0;
}

int usleep(unsigned long microseconds) {
    struct timespec request;
    request.tv_sec = (time_t)(microseconds / 1000000UL);
    request.tv_nsec = (long)((microseconds % 1000000UL) * 1000UL);
    return nanosleep(&request, 0);
}

ssize_t read(int fd, void *buffer, size_t count) {
    if (fd < 3 && !posix_stdio_known) {
        if (ensure_posix_client() != 0) {
            if (fd == STDIN_FILENO) {
                return count == 0 ? 0 : console_read(buffer, count);
            }
            FAIL_ERRNO(EBADF);
        }
    }
    if (fd < 3) {
        if (fd == STDIN_FILENO && posix_stdio_fd[0] == 0) {
            return count == 0 ? 0 : console_read(buffer, count);
        }
        if (posix_stdio_fd[fd] == 0) {
            FAIL_ERRNO(EBADF);
        }
        fd = (int)posix_stdio_fd[fd];
    }
    if (count == 0) {
        return 0;
    }
    if (count > MAX_READ) {
        count = MAX_READ;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_READ;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)count;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DATA) {
        return -1;
    }
    size_t length = reply.words[0];
    if (length > MAX_READ || length > count) {
        return -1;
    }
    for (size_t i = 0; i < length; i++) {
        ((unsigned char *)buffer)[i] =
            (unsigned char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
    }
    return (ssize_t)length;
}

ssize_t write(int fd, const void *buffer, size_t count) {
    if (fd < 3 && !posix_stdio_known) {
        if (ensure_posix_client() != 0) {
            if (fd == STDOUT_FILENO || fd == STDERR_FILENO) {
                return console_write(buffer, count);
            }
            FAIL_ERRNO(EBADF);
        }
    }
    if (fd < 3) {
        if ((fd == STDOUT_FILENO || fd == STDERR_FILENO) &&
            posix_stdio_fd[fd] == 0) {
            return console_write(buffer, count);
        }
        if (posix_stdio_fd[fd] == 0) {
            FAIL_ERRNO(EBADF);
        }
        fd = (int)posix_stdio_fd[fd];
    }
    if (count > MAX_WRITE) {
        count = MAX_WRITE;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_WRITE;
    request.len = 2 + (unsigned int)((count + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)count;
    for (size_t i = 0; i < count; i++) {
        request.words[2 + i / 4] |=
            ((unsigned int)((const unsigned char *)buffer)[i]) << ((i % 4) * 8);
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return (ssize_t)count;
}

int close(int fd) {
    if (fd < 3) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_CLOSE;
    request.len = 1;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        FAIL_ERRNO(EBADF);
    }
    return 0;
}

long capax_spawn(const char *name, unsigned long cap0, unsigned long cap1,
                 unsigned long cap2, unsigned long cap3) {
    size_t length = string_length(name);
    if (length == 0 || length > 16) {
        return -1;
    }
    return syscall6(0x15, (unsigned long)name, length, cap0, cap1, cap2, cap3);
}

long capax_wait(long handle) {
    for (;;) {
        long result = syscall3(0x16, (unsigned long)handle, 1, 0);
        if (result == -8) {
            continue;
        }
        return result;
    }
}

long capax_release(long handle) {
    return syscall3(0x12, (unsigned long)handle, 0, 0);
}

long capax_fork(void) {
    return syscall3(0x2a, 0, 0, 0);
}

long capax_process_pid(long handle) {
    return syscall3(0x2c, (unsigned long)handle, 0, 0);
}

long capax_getpid(void) {
    return syscall3(0x2b, 0, 0, 0);
}

long capax_getppid(void) {
    return syscall3(0x2d, 0, 0, 0);
}

long capax_process_self(void) {
    return syscall3(0x35, 0, 0, 0);
}

long capax_thread_create(unsigned long entry, unsigned long stack, unsigned long tls) {
    return syscall3(0x36, entry, stack, tls);
}

void capax_thread_exit(int status) {
    syscall3(0x37, (unsigned long)status, 0, 0);
    for (;;) {
    }
}

long capax_thread_tls_set(unsigned long tls) {
    return syscall3(0x38, tls, 0, 0);
}

long capax_thread_tls_get(void) {
    return syscall3(0x39, 0, 0, 0);
}

unsigned long capax_counter(void) {
    return (unsigned long)syscall3(0x30, 0, 0, 0);
}

unsigned long capax_counter_freq(void) {
    return (unsigned long)syscall3(0x31, 0, 0, 0);
}

long capax_upcall_arm(unsigned long entry, unsigned long link, unsigned long mask) {
    return syscall4(0x32, entry, link, mask, 0);
}

long capax_upcall_signal(unsigned long handle, unsigned long bits) {
    return syscall3(0x33, handle, bits, 0);
}

__asm__(
    ".global capax_upcall_return\n"
    ".type capax_upcall_return, %function\n"
    "capax_upcall_return:\n"
    "    mov x8, #0x34\n"
    "    svc #0\n"
    "    brk #0\n"
    ".size capax_upcall_return, .-capax_upcall_return\n"
);

long capax_shared_create(long pages) {
    return syscall3(0x19, (unsigned long)pages, 0, 0);
}

long capax_shared_map(long handle) {
    return syscall3(0x1a, (unsigned long)handle, 0, 0);
}

/* Fork must not return in the child before the parent has registered the
 * child with the POSIX service, because that registration clones the parent's
 * fd table. Capability handles are preserved across fork, so a one-shot native
 * notification created before capax_fork acts as a barrier: bit 1 means the
 * parent registered the child, bit 2 means registration failed. */
static long fork_barrier_create(void) {
    return syscall3(SYSCALL_NOTIFICATION_CREATE, 0, 0, 0);
}

static void fork_barrier_signal(long barrier, unsigned int bits) {
    syscall3(SYSCALL_NOTIFICATION_SIGNAL, (unsigned long)barrier,
             (unsigned long)bits, 0);
}

static int fork_barrier_wait(long barrier) {
    unsigned int bits = 0;
    long result;
    do {
        bits = 0;
        result = syscall4(SYSCALL_NOTIFICATION_WAIT, (unsigned long)barrier, 3,
                          (unsigned long)&bits, 1);
    } while (result == -8);
    return result >= 0 && (bits & 1u) != 0;
}

pid_t fork(void) {
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    long barrier = fork_barrier_create();
    if (barrier < 0) {
        errno = EAGAIN;
        return -1;
    }
    long result = capax_fork();
    if (result < 0) {
        capax_release(barrier);
        errno = EAGAIN;
        return -1;
    }
    if (result == 0) {
        posix_registered = 0;
        posix_reply_handle = CAP_POSIX_REPLY;
        posix_ids_known = 0;
        posix_pid_cache = 0;
        posix_ppid_cache = 0;
        posix_stdio_known = 0;
        int barrier_ok = fork_barrier_wait(barrier);
        capax_release(barrier);
        if (!barrier_ok) {
            syscall3(SYSCALL_EXIT, 125, 0, 0);
            for (;;) {
            }
        }
        return 0;
    }
    struct message request;
    request.tag = MSG_POSIX_FORK_CHILD;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    if (endpoint_send_cap_blocking(CAP_POSIX_REQUEST, &request,
                                   (unsigned long)result) < 0) {
        fork_barrier_signal(barrier, 2);
        capax_release(barrier);
        capax_release(result);
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_PID) {
        fork_barrier_signal(barrier, 2);
        capax_release(barrier);
        return -1;
    }
    posix_pid_cache = (pid_t)reply.words[1];
    posix_ppid_cache = (pid_t)reply.words[2];
    posix_ids_known = 1;
    fork_barrier_signal(barrier, 1);
    capax_release(barrier);
    return (pid_t)reply.words[0];
}

pid_t getpid(void) {
    if (!posix_ids_known && fetch_posix_ids() != 0) {
        return -1;
    }
    return posix_pid_cache;
}

pid_t getppid(void) {
    if (!posix_ids_known && fetch_posix_ids() != 0) {
        return -1;
    }
    return posix_ppid_cache;
}

pid_t waitpid(pid_t pid, int *status, int options) {
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_WAIT;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)pid;
    request.words[1] = (unsigned int)options;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag == MSG_POSIX_DONE) {
        FAIL_ERRNO(ECHILD);
    }
    if (reply.tag != MSG_POSIX_WAIT_RESULT) {
        FAIL_ERRNO(ECHILD);
    }
    pid_t result = (pid_t)reply.words[0];
    if (result == 0) {
        return 0;
    }
    if (status != 0) {
        *status = (int)((reply.words[1] & 0xff) << 8);
    }
    return result;
}

static unsigned char argument_storage[384];
static char *argument_pointers[32];
static int argument_count;
#define MAX_ENVIRONMENT 32
static char *environment_pointers[MAX_ENVIRONMENT + 1];
static unsigned char environment_owned[MAX_ENVIRONMENT + 1];
char **environ = environment_pointers;

static long recv_once(unsigned long handle, struct message *msg, long block) {
    return syscall3(0x14, handle, (unsigned long)msg, (unsigned long)block);
}

static void parse_startup_payload(size_t length) {
    size_t argv_start = 0;
    size_t argv_end = length;
    size_t environment_start = length;
    if (length >= 8 && argument_storage[0] == 'C' && argument_storage[1] == 'X' &&
        argument_storage[2] == 'A' && argument_storage[3] == '1') {
        size_t declared = (size_t)argument_storage[4] |
                          ((size_t)argument_storage[5] << 8) |
                          ((size_t)argument_storage[6] << 16) |
                          ((size_t)argument_storage[7] << 24);
        if (declared <= length - 8) {
            argv_start = 8;
            argv_end = 8 + declared;
            environment_start = argv_end;
        }
    }
    argument_count = 0;
    size_t position = argv_start;
    while (position < argv_end && argument_count < 32) {
        argument_pointers[argument_count++] = (char *)&argument_storage[position];
        while (position < argv_end && argument_storage[position] != 0) {
            position++;
        }
        if (position < argv_end) {
            position++;
        }
    }
    argument_pointers[argument_count] = 0;
    size_t environment_count = 0;
    position = environment_start;
    while (position < length && environment_count < MAX_ENVIRONMENT) {
        environment_pointers[environment_count] = (char *)&argument_storage[position];
        environment_owned[environment_count] = 0;
        environment_count++;
        while (position < length && argument_storage[position] != 0) {
            position++;
        }
        if (position < length) {
            position++;
        }
    }
    environment_pointers[environment_count] = 0;
    environment_owned[environment_count] = 0;
}

static void read_arguments(unsigned long argv_handle) {
    size_t length = 0;
    int started = 0;
    unsigned long handle = argv_handle == 0 ? CAP_ARGV : argv_handle;
    for (;;) {
        struct message reply;
        long result = recv_once(handle, &reply, started ? 1 : 0);
        if (result == -8) {
            if (!started) {
                return;
            }
            continue;
        }
        if (result < 0) {
            return;
        }
        if (reply.tag == MSG_ARGV_CHUNK) {
            started = 1;
            size_t count = reply.words[0];
            if (count > 52 || length + count > sizeof(argument_storage)) {
                return;
            }
            for (size_t i = 0; i < count; i++) {
                argument_storage[length + i] =
                    (unsigned char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
            }
            length += count;
        } else if (reply.tag == MSG_ARGV_END) {
            break;
        } else {
            return;
        }
    }
    parse_startup_payload(length);
}

static int environment_entry_matches(const char *entry, const char *name, size_t name_length) {
    size_t index = 0;
    while (index < name_length) {
        if (entry[index] != name[index]) {
            return 0;
        }
        index++;
    }
    return entry[name_length] == '=';
}

char *getenv(const char *name) {
    if (name == 0 || name[0] == 0) {
        return 0;
    }
    size_t name_length = string_length(name);
    for (size_t index = 0; environ != 0 && environ[index] != 0; index++) {
        if (environment_entry_matches(environ[index], name, name_length)) {
            return environ[index] + name_length + 1;
        }
    }
    return 0;
}

static char *environment_allocate(const char *name, size_t name_length,
                                  const char *value, size_t value_length) {
    size_t total = name_length + 1 + value_length + 1;
    char *entry = (char *)malloc(total);
    if (entry == 0) {
        return 0;
    }
    size_t index = 0;
    while (index < name_length) {
        entry[index] = name[index];
        index++;
    }
    entry[name_length] = '=';
    index = 0;
    while (index < value_length) {
        entry[name_length + 1 + index] = value[index];
        index++;
    }
    entry[name_length + 1 + value_length] = 0;
    return entry;
}

int setenv(const char *name, const char *value, int overwrite) {
    if (name == 0 || value == 0 || name[0] == 0) {
        errno = EINVAL;
        return -1;
    }
    size_t name_length = string_length(name);
    for (size_t index = 0; index < name_length; index++) {
        if (name[index] == '=') {
            errno = EINVAL;
            return -1;
        }
    }
    size_t value_length = string_length(value);
    size_t count = 0;
    for (; environ != 0 && environ[count] != 0; count++) {
        if (environment_entry_matches(environ[count], name, name_length)) {
            if (!overwrite) {
                return 0;
            }
            char *entry = environment_allocate(name, name_length, value, value_length);
            if (entry == 0) {
                errno = ENOMEM;
                return -1;
            }
            if (environment_owned[count]) {
                free(environ[count]);
            }
            environ[count] = entry;
            environment_owned[count] = 1;
            return 0;
        }
    }
    if (count >= MAX_ENVIRONMENT) {
        errno = ENOMEM;
        return -1;
    }
    char *entry = environment_allocate(name, name_length, value, value_length);
    if (entry == 0) {
        errno = ENOMEM;
        return -1;
    }
    environ[count] = entry;
    environment_owned[count] = 1;
    environ[count + 1] = 0;
    environment_owned[count + 1] = 0;
    return 0;
}

int unsetenv(const char *name) {
    if (name == 0 || name[0] == 0) {
        errno = EINVAL;
        return -1;
    }
    size_t name_length = string_length(name);
    for (size_t index = 0; index < name_length; index++) {
        if (name[index] == '=') {
            errno = EINVAL;
            return -1;
        }
    }
    size_t index = 0;
    while (environ != 0 && environ[index] != 0) {
        if (environment_entry_matches(environ[index], name, name_length)) {
            if (environment_owned[index]) {
                free(environ[index]);
            }
            size_t shift = index;
            while (environ[shift + 1] != 0) {
                environ[shift] = environ[shift + 1];
                environment_owned[shift] = environment_owned[shift + 1];
                shift++;
            }
            environ[shift] = 0;
            environment_owned[shift] = 0;
        } else {
            index++;
        }
    }
    return 0;
}

int putenv(char *string) {
    if (string == 0) {
        errno = EINVAL;
        return -1;
    }
    size_t name_length = 0;
    while (string[name_length] != 0 && string[name_length] != '=') {
        name_length++;
    }
    if (name_length == 0 || string[name_length] != '=') {
        errno = EINVAL;
        return -1;
    }
    size_t count = 0;
    if (environ != 0) {
        while (environ[count] != 0) {
            if (environment_entry_matches(environ[count], string, name_length)) {
                if (environment_owned[count] && environ[count] != string) {
                    free(environ[count]);
                }
                environ[count] = string;
                environment_owned[count] = 0;
                return 0;
            }
            count++;
        }
        if (count >= MAX_ENVIRONMENT) {
            errno = ENOMEM;
            return -1;
        }
        environ[count] = string;
        environment_owned[count] = 0;
        environ[count + 1] = 0;
        environment_owned[count + 1] = 0;
    }
    return 0;
}

int clearenv(void) {
    if (environ != 0) {
        size_t index = 0;
        while (index < MAX_ENVIRONMENT + 1 && environ[index] != 0) {
            if (environment_owned[index]) {
                free(environ[index]);
            }
            environ[index] = 0;
            environment_owned[index] = 0;
            index++;
        }
    }
    return 0;
}

long capax_spawn_caps(const char *name, const unsigned long *caps, unsigned long count) {
    if (name == 0 || caps == 0 || count == 0 || count > 8) {
        return -1;
    }
    size_t length = string_length(name);
    if (length == 0 || length > 16) {
        return -1;
    }
    unsigned int handles[8];
    for (unsigned long i = 0; i < count; i++) {
        handles[i] = (unsigned int)caps[i];
    }
    return syscall6(0x29, (unsigned long)name, length,
                    (unsigned long)handles, count, 0, 0);
}

static long setup_startup_endpoint(const unsigned char *payload, size_t length) {
    long endpoint = syscall3(0x10, 0, 0, 0);
    if (endpoint < 0) {
        return endpoint;
    }
    size_t offset = 0;
    while (offset < length) {
        size_t chunk = length - offset;
        if (chunk > 52) {
            chunk = 52;
        }
        struct message request;
        request.tag = MSG_ARGV_CHUNK;
        request.len = 1 + (unsigned int)((chunk + 3) / 4);
        for (unsigned int i = 0; i < 14; i++) {
            request.words[i] = 0;
        }
        request.words[0] = (unsigned int)chunk;
        for (size_t i = 0; i < chunk; i++) {
            request.words[1 + i / 4] |=
                ((unsigned int)payload[offset + i]) << ((i % 4) * 8);
        }
        long result;
        do {
            result = syscall3(0x13, (unsigned long)endpoint,
                              (unsigned long)&request, 1);
        } while (result == -8);
        if (result < 0) {
            capax_release(endpoint);
            return result;
        }
        offset += chunk;
    }
    struct message end;
    end.tag = MSG_ARGV_END;
    end.len = 0;
    for (unsigned int i = 0; i < 14; i++) {
        end.words[i] = 0;
    }
    long result;
    do {
        result = syscall3(0x13, (unsigned long)endpoint, (unsigned long)&end, 1);
    } while (result == -8);
    if (result < 0) {
        capax_release(endpoint);
        return result;
    }
    return endpoint;
}

long capax_setup_argv(const char *stream, unsigned long length) {
    if (stream == 0 || length == 0 || length > 7 * 52) {
        return -1;
    }
    unsigned char payload[7 * 52];
    size_t total = 8 + (size_t)length;
    if (total > sizeof(payload)) {
        return -1;
    }
    payload[0] = 'C';
    payload[1] = 'X';
    payload[2] = 'A';
    payload[3] = '1';
    payload[4] = (unsigned char)(length & 0xff);
    payload[5] = (unsigned char)((length >> 8) & 0xff);
    payload[6] = (unsigned char)((length >> 16) & 0xff);
    payload[7] = (unsigned char)((length >> 24) & 0xff);
    for (size_t index = 0; index < length; index++) {
        payload[8 + index] = (unsigned char)stream[index];
    }
    for (size_t entry = 0; environ != 0 && environ[entry] != 0; entry++) {
        size_t entry_length = string_length(environ[entry]);
        if (total + entry_length + 1 > sizeof(payload)) {
            return -1;
        }
        for (size_t index = 0; index < entry_length; index++) {
            payload[total + index] = (unsigned char)environ[entry][index];
        }
        payload[total + entry_length] = 0;
        total += entry_length + 1;
    }
    return setup_startup_endpoint(payload, total);
}

#define MAX_DIRS 2
#define MAX_DIR_ENTRIES 32
#define MAX_DIR_NAME 255

struct __capax_dir {
    int used;
    int count;
    int index;
    unsigned short lengths[MAX_DIR_ENTRIES];
    char names[MAX_DIR_ENTRIES][MAX_DIR_NAME];
};

static struct __capax_dir directories[MAX_DIRS];
static struct dirent current_dirent;

DIR *opendir(const char *path) {
    if (path == 0) {
        return 0;
    }
    size_t length = string_length(path);
    if (length == 0 || length > MAX_PATH) {
        return 0;
    }
    DIR *directory = 0;
    for (int i = 0; i < MAX_DIRS; i++) {
        if (!directories[i].used) {
            directory = &directories[i];
            break;
        }
    }
    if (directory == 0) {
        return 0;
    }
    directory->used = 1;
    directory->count = 0;
    directory->index = 0;
    if (ensure_posix_client() != 0) {
        directory->used = 0;
        return 0;
    }
    int staged = length > MAX_INLINE_PATH;
    if (staged && stage_path(path, length) != 0) {
        directory->used = 0;
        return 0;
    }
    struct message request;
    request.tag = MSG_POSIX_LIST;
    request.len = staged ? 2 : 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = staged ? 0 : (unsigned int)length;
    request.words[1] = 0;
    if (!staged) {
        for (size_t i = 0; i < length; i++) {
            request.words[2 + i / 4] |=
                ((unsigned int)(unsigned char)path[i]) << ((i % 4) * 8);
        }
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        directory->used = 0;
        return 0;
    }
    unsigned char pending[MAX_DIR_NAME + 1];
    size_t pending_total = 0;
    for (;;) {
        struct message reply;
        if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
            directory->used = 0;
            return 0;
        }
        if (reply.tag == MSG_POSIX_NAME) {
            size_t name_length = reply.words[0];
            if (name_length == 0 || name_length > MAX_DIR_NAME) {
                continue;
            }
            if (directory->count < MAX_DIR_ENTRIES) {
                int slot = directory->count;
                directory->lengths[slot] = (unsigned short)name_length;
                for (size_t i = 0; i < name_length; i++) {
                    directory->names[slot][i] =
                        (char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
                }
                directory->count++;
            }
        } else if (reply.tag == MSG_POSIX_NAME_PART) {
            size_t total = reply.words[0];
            size_t offset = reply.words[1];
            size_t chunk = reply.words[2];
            if (total == 0 || total > MAX_DIR_NAME || chunk == 0 ||
                chunk > MAX_NAME_CHUNK || offset + chunk > total) {
                continue;
            }
            if (offset == 0) {
                pending_total = total;
            }
            if (pending_total != total) {
                continue;
            }
            for (size_t i = 0; i < chunk; i++) {
                pending[offset + i] =
                    (unsigned char)((reply.words[3 + i / 4] >> ((i % 4) * 8)) & 0xff);
            }
            if (offset + chunk == total && directory->count < MAX_DIR_ENTRIES) {
                int slot = directory->count;
                directory->lengths[slot] = (unsigned short)total;
                for (size_t i = 0; i < total; i++) {
                    directory->names[slot][i] = (char)pending[i];
                }
                directory->count++;
                pending_total = 0;
            }
        } else if (reply.tag == MSG_POSIX_DONE) {
            if (reply.words[0] != 0) {
                directory->used = 0;
                return 0;
            }
            return directory;
        } else {
            directory->used = 0;
            return 0;
        }
    }
}

struct dirent *readdir(DIR *directory) {
    if (directory == 0 || !directory->used || directory->index >= directory->count) {
        return 0;
    }
    int slot = directory->index++;
    size_t length = directory->lengths[slot];
    current_dirent.d_ino = (unsigned long)(slot + 1);
    current_dirent.d_off = (unsigned long)directory->index;
    current_dirent.d_reclen = (unsigned short)(length + 1);
    current_dirent.d_type = DT_UNKNOWN;
    for (size_t i = 0; i < length; i++) {
        current_dirent.d_name[i] = directory->names[slot][i];
    }
    current_dirent.d_name[length] = 0;
    return &current_dirent;
}

int closedir(DIR *directory) {
    if (directory == 0 || !directory->used) {
        return -1;
    }
    directory->used = 0;
    return 0;
}

static void posix_exec_reset(void) {
    if (ensure_posix_client() != 0) {
        return;
    }
    struct message request;
    request.tag = MSG_POSIX_EXEC_RESET;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return;
    }
    struct message reply;
    (void)endpoint_recv_blocking(posix_reply_handle, &reply);
}

int execv(const char *path, char *const argv[]) {
    if (path == 0 || argv == 0) {
        FAIL_ERRNO(EINVAL);
    }
    char stream[384];
    size_t length = 0;
    for (int i = 0; argv[i] != 0; i++) {
        size_t item = string_length(argv[i]);
        if (length + item + 1 > sizeof(stream)) {
            FAIL_ERRNO(E2BIG);
        }
        for (size_t j = 0; j < item; j++) {
            stream[length + j] = argv[i][j];
        }
        length += item;
        stream[length] = 0;
        length++;
    }
    long endpoint = capax_setup_argv(stream, (unsigned long)length);
    if (endpoint < 0) {
        FAIL_ERRNO(ENOMEM);
    }
    size_t path_length = string_length(path);
    if (path_length == 0 || path_length > 16) {
        capax_release(endpoint);
        FAIL_ERRNO(ENOENT);
    }
    posix_exec_reset();
    long result = syscall3(0x18, (unsigned long)path, (unsigned long)path_length,
                           (unsigned long)endpoint);
    capax_release(endpoint);
    if (result < 0) {
        errno = ENOENT;
        return -1;
    }
    return 0;
}


static int signal_get_action(int signum, unsigned long *handler,
                             unsigned int *flags, unsigned long *mask,
                             unsigned int *default_action) {
    if (handler == 0 || flags == 0 || mask == 0 || default_action == 0) {
        return -1;
    }
    long endpoint = syscall3(0x10, 0, 0, 0);
    if (endpoint < 0) {
        return -1;
    }
    long transferred = syscall3(0x11, (unsigned long)endpoint,
                                (unsigned long)(16 | 32 | 256 | 512), 0);
    if (transferred < 0) {
        capax_release(endpoint);
        return -1;
    }
    struct message request;
    request.tag = MSG_POSIX_SIGNAL_ACTION;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)signum;
    fill_client_ids(&request);
    if (endpoint_send_cap_blocking(CAP_POSIX_REQUEST, &request,
                                   (unsigned long)transferred) < 0) {
        capax_release(transferred);
        capax_release(endpoint);
        return -1;
    }
    struct message reply;
    int ok = endpoint_recv_blocking((unsigned long)endpoint, &reply) >= 0 &&
             reply.tag == MSG_POSIX_SIGNAL_ACTION_RESULT;
    if (ok) {
        *handler = ((unsigned long)reply.words[1] << 32) | reply.words[0];
        *flags = reply.words[2];
        *mask = reply.words[3] & 0x7fffffffu;
        *default_action = reply.words[4];
    }
    capax_release(endpoint);
    return ok ? 0 : -1;
}

static void signal_dispatch_one(int signum) {
    unsigned long handler = 0;
    unsigned int flags = 0;
    unsigned long mask = 0;
    unsigned int default_action = 0;
    if (signal_get_action(signum, &handler, &flags, &mask,
                          &default_action) != 0) {
        return;
    }
    (void)flags;
    (void)mask;
    if (handler == 1) {
        return;
    }
    if (handler == 0) {
        if (default_action == 1) {
            _exit(128 + signum);
        }
        return;
    }
    posix_signal_active = 1;
    ((sighandler_t)handler)(signum);
    posix_signal_active = 0;
}

static void signal_deliver_pending(void) {
    if (!posix_sigchld_pending || posix_signal_active) {
        return;
    }
    if ((posix_signal_mask & (1UL << (SIGCHLD - 1))) != 0) {
        return;
    }
    posix_sigchld_pending = 0;
    signal_dispatch_one(SIGCHLD);
}

static void capax_signal_dispatch(unsigned int bits) {
    if ((bits & CAPAX_EVENT_CHILD_EXIT) != 0) {
        bits &= ~CAPAX_EVENT_CHILD_EXIT;
        posix_sigchld_pending = 1;
        signal_deliver_pending();
    }
    for (int signum = 1; signum < NSIG; signum++) {
        unsigned int bit = 1u << (unsigned int)(signum - 1);
        if ((bits & bit) == 0) {
            continue;
        }
        signal_dispatch_one(signum);
    }
    signal_deliver_pending();
}

static int send_signal_request(unsigned int tag, struct message *request,
                               struct message *reply) {
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    fill_client_ids(request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, request) < 0) {
        return -1;
    }
    if (endpoint_recv_blocking(posix_reply_handle, reply) < 0) {
        return -1;
    }
    return 0;
}

int sigaction(int signum, const struct sigaction *act,
              struct sigaction *oldact) {
    if (signum <= 0 || signum >= NSIG) {
        return -1;
    }
    struct message request;
    request.tag = MSG_POSIX_SIGACTION;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)signum;
    if (act != 0) {
        unsigned long handler = (unsigned long)act->sa_handler;
        request.words[1] = (unsigned int)handler;
        request.words[2] = (unsigned int)(handler >> 32);
        request.words[3] = (unsigned int)act->sa_flags;
        request.words[4] = (unsigned int)act->sa_mask;
        request.words[5] = 1;
    }
    struct message reply;
    if (send_signal_request(MSG_POSIX_SIGACTION, &request, &reply) != 0) {
        return -1;
    }
    if (reply.tag == MSG_POSIX_DONE) {
        return -1;
    }
    if (reply.tag != MSG_POSIX_SIGACTION_RESULT) {
        return -1;
    }
    if (oldact != 0) {
        oldact->sa_handler = (sighandler_t)(
            ((unsigned long)reply.words[1] << 32) | reply.words[0]);
        oldact->sa_flags = (int)reply.words[2];
        oldact->sa_mask = (sigset_t)reply.words[3];
    }
    return 0;
}

sighandler_t signal(int signum, sighandler_t handler) {
    struct sigaction action;
    struct sigaction old;
    action.sa_handler = handler;
    action.sa_mask = 0;
    action.sa_flags = 0;
    if (sigaction(signum, &action, &old) != 0) {
        return SIG_ERR;
    }
    return old.sa_handler;
}

int sigprocmask(int how, const sigset_t *set, sigset_t *oldset) {
    struct message request;
    request.tag = MSG_POSIX_SIGPROCMASK;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)how;
    if (set != 0) {
        request.words[1] = (unsigned int)*set;
        request.words[2] = 1;
    }
    struct message reply;
    if (send_signal_request(MSG_POSIX_SIGPROCMASK, &request, &reply) != 0) {
        return -1;
    }
    if (reply.tag == MSG_POSIX_DONE) {
        return -1;
    }
    if (reply.tag != MSG_POSIX_SIGMASK_RESULT) {
        return -1;
    }
    if (oldset != 0) {
        *oldset = (sigset_t)reply.words[0];
    }
    posix_signal_mask = reply.words[1] & 0x7fffffffu;
    capax_upcall_arm((unsigned long)capax_signal_dispatch,
                     (unsigned long)capax_upcall_return, posix_signal_mask);
    signal_deliver_pending();
    return 0;
}

int kill(pid_t pid, int sig) {
    struct message request;
    request.tag = MSG_POSIX_KILL;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)pid;
    request.words[1] = (unsigned int)sig;
    struct message reply;
    if (send_signal_request(MSG_POSIX_KILL, &request, &reply) != 0) {
        return -1;
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

int raise(int sig) {
    return kill(getpid(), sig);
}

int sigemptyset(sigset_t *set) {
    if (set == 0) {
        return -1;
    }
    *set = 0;
    return 0;
}

int sigfillset(sigset_t *set) {
    if (set == 0) {
        return -1;
    }
    *set = (sigset_t)((1UL << (NSIG - 1)) - 1UL);
    return 0;
}

int sigaddset(sigset_t *set, int signum) {
    if (set == 0 || signum <= 0 || signum >= NSIG) {
        return -1;
    }
    *set |= (sigset_t)1 << (unsigned int)(signum - 1);
    return 0;
}

int sigdelset(sigset_t *set, int signum) {
    if (set == 0 || signum <= 0 || signum >= NSIG) {
        return -1;
    }
    *set &= ~((sigset_t)1 << (unsigned int)(signum - 1));
    return 0;
}

int sigismember(const sigset_t *set, int signum) {
    if (set == 0 || signum <= 0 || signum >= NSIG) {
        return -1;
    }
    return ((*set & ((sigset_t)1 << (unsigned int)(signum - 1))) != 0) ? 1 : 0;
}

int pipe(int pipefd[2]) {
    if (pipefd == 0) {
        FAIL_ERRNO(EINVAL);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_PIPE;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_PIPE_RESULT || reply.words[0] != 0) {
        FAIL_ERRNO(EMFILE);
    }
    pipefd[0] = (int)reply.words[1];
    pipefd[1] = (int)reply.words[2];
    return 0;
}

int dup(int oldfd) {
    if (oldfd < 0) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_DUP;
    request.len = 1;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)oldfd;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0 ||
        reply.tag != MSG_POSIX_FD || reply.words[0] != 0) {
        return -1;
    }
    return (int)reply.words[1];
}

int dup2(int oldfd, int newfd) {
    if (oldfd < 0 || newfd < 0) {
        return -1;
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_DUP2;
    request.len = 14;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)oldfd;
    request.words[1] = (unsigned int)newfd;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    if (newfd < 3) {
        if (reply.words[1] != 0) {
            posix_stdio_fd[newfd] = reply.words[1];
        } else if (oldfd < 3) {
            posix_stdio_fd[newfd] = posix_stdio_fd[oldfd];
        } else {
            posix_stdio_fd[newfd] = (unsigned int)oldfd;
        }
    }
    return newfd;
}

int capax_stdio_is_default(int fd) {
    if (fd < 0 || fd >= 3) {
        return 0;
    }
    if (ensure_posix_client() != 0) {
        return 0;
    }
    return posix_stdio_fd[fd] == 0;
}

int capax_stdio_reset(int fd) {
    if (fd < 0 || fd >= 3) {
        FAIL_ERRNO(EINVAL);
    }
    if (ensure_posix_client() != 0) {
        FAIL_ERRNO(EIO);
    }
    struct message request;
    request.tag = MSG_POSIX_STDIO_RESET;
    request.len = 1;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    fill_client_ids(&request);
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        FAIL_ERRNO(EIO);
    }
    struct message reply;
    if (endpoint_recv_blocking(posix_reply_handle, &reply) < 0) {
        FAIL_ERRNO(EIO);
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    posix_stdio_fd[fd] = 0;
    return 0;
}

#define MALLOC_STATIC_MAGIC 0x53544154UL
#define MALLOC_MMAP_MAGIC 0x4d4d4150UL
#define MALLOC_MMAP_THRESHOLD 8192UL

struct malloc_block {
    unsigned long size;
    struct malloc_block *next;
    unsigned long free;
    unsigned long pad;
};

static unsigned char malloc_heap[64 * 1024] __attribute__((aligned(16)));
static struct malloc_block *malloc_head = 0;
static volatile int malloc_lock = 0;

static void malloc_lock_acquire(void) {
    while (__atomic_test_and_set(&malloc_lock, __ATOMIC_ACQUIRE)) {
    }
}

static void malloc_lock_release(void) {
    __atomic_clear(&malloc_lock, __ATOMIC_RELEASE);
}

static void malloc_init(void) {
    if (malloc_head != 0) {
        return;
    }
    malloc_head = (struct malloc_block *)malloc_heap;
    malloc_head->size = sizeof(malloc_heap) - sizeof(struct malloc_block);
    malloc_head->next = 0;
    malloc_head->free = 1;
    malloc_head->pad = MALLOC_STATIC_MAGIC;
}

static void *malloc_mmap_block(size_t size) {
    if (size > (size_t)-1 - sizeof(struct malloc_block)) {
        errno = ENOMEM;
        return 0;
    }
    size_t payload = (size + 15UL) & ~15UL;
    size_t total = payload + sizeof(struct malloc_block);
    size_t pages = (total + 4095UL) / 4096UL;
    if (pages == 0 || pages > 256) {
        errno = ENOMEM;
        return 0;
    }
    void *region = mmap(0, pages * 4096UL, PROT_READ | PROT_WRITE,
                        MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (region == MAP_FAILED) {
        errno = ENOMEM;
        return 0;
    }
    struct malloc_block *block = (struct malloc_block *)region;
    block->size = payload;
    block->next = 0;
    block->free = 0;
    block->pad = MALLOC_MMAP_MAGIC;
    return (void *)(block + 1);
}

void *malloc(size_t size) {
    if (size == 0) {
        size = 1;
    }
    if (size > (size_t)-1 - 16) {
        errno = ENOMEM;
        return 0;
    }
    size = (size + 15UL) & ~15UL;
    if (size > MALLOC_MMAP_THRESHOLD) {
        return malloc_mmap_block(size);
    }
    malloc_lock_acquire();
    malloc_init();
    struct malloc_block *block = malloc_head;
    while (block != 0) {
        if (block->free && block->size >= size) {
            if (block->size >= size + sizeof(struct malloc_block) + 16) {
                struct malloc_block *remainder =
                    (struct malloc_block *)((unsigned char *)(block + 1) + size);
                remainder->size = block->size - size - sizeof(struct malloc_block);
                remainder->next = block->next;
                remainder->free = 1;
                remainder->pad = MALLOC_STATIC_MAGIC;
                block->size = size;
                block->next = remainder;
            }
            block->free = 0;
            malloc_lock_release();
            return (void *)(block + 1);
        }
        block = block->next;
    }
    malloc_lock_release();
    return malloc_mmap_block(size);
}

void free(void *pointer) {
    if (pointer == 0) {
        return;
    }
    struct malloc_block *block =
        ((struct malloc_block *)pointer) - 1;
    if (block->pad == MALLOC_MMAP_MAGIC) {
        size_t total = (size_t)block->size + sizeof(struct malloc_block);
        size_t bytes = (total + 4095UL) & ~4095UL;
        (void)munmap(block, bytes);
        return;
    }
    malloc_lock_acquire();
    block->free = 1;
    struct malloc_block *cursor = malloc_head;
    while (cursor != 0 && cursor->next != 0) {
        if (cursor->free && cursor->next->free) {
            cursor->size += sizeof(struct malloc_block) + cursor->next->size;
            cursor->next = cursor->next->next;
        } else {
            cursor = cursor->next;
        }
    }
    malloc_lock_release();
}

void *calloc(size_t count, size_t size) {
    if (count != 0 && size > (size_t)-1 / count) {
        errno = ENOMEM;
        return 0;
    }
    size_t total = count * size;
    unsigned char *memory = (unsigned char *)malloc(total);
    if (memory == 0) {
        return 0;
    }
    for (size_t i = 0; i < total; i++) {
        memory[i] = 0;
    }
    return memory;
}

void *realloc(void *pointer, size_t size) {
    if (pointer == 0) {
        return malloc(size);
    }
    if (size == 0) {
        free(pointer);
        return 0;
    }
    struct malloc_block *block = ((struct malloc_block *)pointer) - 1;
    size_t old_size = (size_t)block->size;
    unsigned char *memory = (unsigned char *)malloc(size);
    if (memory == 0) {
        return 0;
    }
    size_t copy = old_size < size ? old_size : size;
    for (size_t i = 0; i < copy; i++) {
        memory[i] = ((unsigned char *)pointer)[i];
    }
    free(pointer);
    return memory;
}

struct stdio_output {
    char *buffer;
    size_t capacity;
    size_t length;
};

static void stdio_emit(struct stdio_output *out, char character) {
    if (out->length < out->capacity) {
        out->buffer[out->length] = character;
    }
    out->length++;
}

static void stdio_emit_text(struct stdio_output *out, const char *text) {
    while (*text != 0) {
        stdio_emit(out, *text);
        text++;
    }
}

static void stdio_emit_padded(struct stdio_output *out, const char *text,
                              int width, int left, char padding) {
    int length = 0;
    while (text[length] != 0) {
        length++;
    }
    if (!left) {
        for (int i = length; i < width; i++) {
            stdio_emit(out, padding);
        }
    }
    stdio_emit_text(out, text);
    if (left) {
        for (int i = length; i < width; i++) {
            stdio_emit(out, ' ');
        }
    }
}

static void stdio_emit_unsigned(struct stdio_output *out, unsigned long long value,
                                int base, int upper, int negative, int width,
                                int left, int zero_pad, int prefix) {
    char digits[64];
    const char *alphabet = upper ? "0123456789ABCDEF" : "0123456789abcdef";
    int count = 0;
    char sign = negative ? '-' : 0;
    if (value == 0) {
        digits[count++] = '0';
    } else {
        while (value != 0) {
            digits[count++] = alphabet[value % (unsigned long long)base];
            value /= (unsigned long long)base;
        }
    }
    char body[80];
    int position = 0;
    if (sign != 0) {
        body[position++] = sign;
    }
    if (prefix) {
        body[position++] = '0';
        body[position++] = 'x';
    }
    for (int i = count - 1; i >= 0; i--) {
        body[position++] = digits[i];
    }
    body[position] = 0;
    if (zero_pad && !left) {
        if (sign != 0) {
            stdio_emit(out, sign);
            for (int i = position; i < width; i++) {
                stdio_emit(out, '0');
            }
            for (int i = 1; i < position; i++) {
                stdio_emit(out, body[i]);
            }
        } else {
            int prefix_length = prefix ? 2 : 0;
            for (int i = 0; i < prefix_length; i++) {
                stdio_emit(out, body[i]);
            }
            for (int i = position; i < width; i++) {
                stdio_emit(out, '0');
            }
            for (int i = prefix_length; i < position; i++) {
                stdio_emit(out, body[i]);
            }
        }
    } else {
        stdio_emit_padded(out, body, width, left, ' ');
    }
}

static int stdio_format(struct stdio_output *out, const char *format, va_list arguments) {
    while (*format != 0) {
        if (*format != '%') {
            stdio_emit(out, *format++);
            continue;
        }
        format++;
        if (*format == '%') {
            stdio_emit(out, '%');
            format++;
            continue;
        }
        int left = 0;
        int zero_pad = 0;
        int alternate = 0;
        while (*format == '-' || *format == '0' || *format == '#' || *format == '+' || *format == ' ') {
            if (*format == '-') {
                left = 1;
            } else if (*format == '0') {
                zero_pad = 1;
            } else if (*format == '#') {
                alternate = 1;
            }
            format++;
        }
        int width = 0;
        while (*format >= '0' && *format <= '9') {
            width = width * 10 + (*format - '0');
            format++;
        }
        int precision = -1;
        if (*format == '.') {
            format++;
            precision = 0;
            while (*format >= '0' && *format <= '9') {
                precision = precision * 10 + (*format - '0');
                format++;
            }
        }
        int long_count = 0;
        int size_z = 0;
        while (*format == 'l' || *format == 'z') {
            if (*format == 'z') {
                size_z = 1;
            } else {
                long_count++;
            }
            format++;
        }
        if (*format == 's') {
            const char *text = va_arg(arguments, const char *);
            if (text == 0) {
                text = "(null)";
            }
            int length = 0;
            while (text[length] != 0) {
                length++;
            }
            if (precision >= 0 && precision < length) {
                length = precision;
            }
            if (!left) {
                for (int i = length; i < width; i++) {
                    stdio_emit(out, ' ');
                }
            }
            for (int i = 0; i < length; i++) {
                stdio_emit(out, text[i]);
            }
            if (left) {
                for (int i = length; i < width; i++) {
                    stdio_emit(out, ' ');
                }
            }
            format++;
        } else if (*format == 'c') {
            char character = (char)va_arg(arguments, int);
            char buffer[2];
            buffer[0] = character;
            buffer[1] = 0;
            stdio_emit_padded(out, buffer, width, left, ' ');
            format++;
        } else if (*format == 'd' || *format == 'i' || *format == 'u' ||
                   *format == 'x' || *format == 'X' || *format == 'p') {
            int is_signed = *format == 'd' || *format == 'i';
            int base = (*format == 'x' || *format == 'X' || *format == 'p') ? 16 : 10;
            int upper = *format == 'X' || *format == 'p';
            int prefix = *format == 'p' || (alternate && base == 16);
            unsigned long long magnitude = 0;
            int negative = 0;
            if (*format == 'p') {
                magnitude = (unsigned long long)(unsigned long)va_arg(arguments, void *);
            } else if (is_signed) {
                long long signed_value;
                if (long_count >= 2) {
                    signed_value = va_arg(arguments, long long);
                } else if (long_count == 1 || size_z) {
                    signed_value = va_arg(arguments, long);
                } else {
                    signed_value = va_arg(arguments, int);
                }
                if (signed_value < 0) {
                    negative = 1;
                    magnitude = (unsigned long long)(-(signed_value + 1)) + 1ULL;
                } else {
                    magnitude = (unsigned long long)signed_value;
                }
            } else {
                if (long_count >= 2) {
                    magnitude = va_arg(arguments, unsigned long long);
                } else if (long_count == 1 || size_z) {
                    magnitude = va_arg(arguments, unsigned long);
                } else {
                    magnitude = va_arg(arguments, unsigned int);
                }
            }
            stdio_emit_unsigned(out, magnitude, base, upper, negative, width, left,
                                zero_pad, prefix);
            format++;
        } else {
            stdio_emit(out, '%');
            if (*format != 0) {
                stdio_emit(out, *format++);
            }
        }
    }
    if (out->capacity > 0) {
        size_t index = out->length < out->capacity ? out->length : out->capacity - 1;
        out->buffer[index] = 0;
    }
    return (int)out->length;
}

int vsnprintf(char *buffer, size_t size, const char *format, va_list arguments) {
    struct stdio_output out;
    out.buffer = buffer;
    out.capacity = size;
    out.length = 0;
    return stdio_format(&out, format, arguments);
}

int snprintf(char *buffer, size_t size, const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    int result = vsnprintf(buffer, size, format, arguments);
    va_end(arguments);
    return result;
}

static size_t stdio_write_all(int fd, const void *pointer, size_t count) {
    const unsigned char *bytes = (const unsigned char *)pointer;
    size_t total = 0;
    while (total < count) {
        ssize_t written = write(fd, bytes + total, count - total);
        if (written <= 0) {
            return total;
        }
        total += (size_t)written;
    }
    return total;
}

int printf(const char *format, ...) {
    char buffer[1024];
    va_list arguments;
    va_start(arguments, format);
    int length = vsnprintf(buffer, sizeof(buffer), format, arguments);
    va_end(arguments);
    if (length < 0) {
        return -1;
    }
    size_t available = (size_t)length < sizeof(buffer) ? (size_t)length : sizeof(buffer) - 1;
    (void)stdio_write_all(1, buffer, available);
    return length;
}

int fprintf(FILE *stream, const char *format, ...) {
    if (stream == 0) {
        return -1;
    }
    char buffer[1024];
    va_list arguments;
    va_start(arguments, format);
    int length = vsnprintf(buffer, sizeof(buffer), format, arguments);
    va_end(arguments);
    if (length < 0) {
        return -1;
    }
    size_t available = (size_t)length < sizeof(buffer) ? (size_t)length : sizeof(buffer) - 1;
    size_t written = stdio_write_all(stream->fd, buffer, available);
    if (written != available) {
        stream->error = 1;
    }
    return length;
}

static FILE stdio_stdin = {0, 0, 0, -1};
static FILE stdio_stdout = {1, 0, 0, -1};
static FILE stdio_stderr = {2, 0, 0, -1};
FILE *stdin = &stdio_stdin;
FILE *stdout = &stdio_stdout;
FILE *stderr = &stdio_stderr;

FILE *fopen(const char *path, const char *mode) {
    if (path == 0 || mode == 0 || mode[0] == 0) {
        errno = EINVAL;
        return 0;
    }
    int flags;
    int plus = mode[1] == '+' || (mode[0] == '+' && mode[1] != 0);
    if (mode[0] == 'r') {
        flags = plus ? O_RDWR : O_RDONLY;
    } else if (mode[0] == 'w') {
        flags = (plus ? O_RDWR : O_WRONLY) | O_CREAT | O_TRUNC;
    } else if (mode[0] == 'a') {
        flags = (plus ? O_RDWR | O_CREAT : O_WRONLY | O_CREAT) | O_APPEND;
    } else {
        return 0;
    }
    int fd = open(path, flags);
    if (fd < 0) {
        return 0;
    }
    if (mode[0] == 'a') {
        (void)lseek(fd, 0, SEEK_END);
    }
    FILE *file = (FILE *)malloc(sizeof(FILE));
    if (file == 0) {
        close(fd);
        errno = ENOMEM;
        return 0;
    }
    file->fd = fd;
    file->error = 0;
    file->eof = 0;
    file->ungetc = -1;
    return file;
}

int fclose(FILE *stream) {
    if (stream == 0) {
        return -1;
    }
    int result = close(stream->fd);
    if (stream != &stdio_stdin && stream != &stdio_stdout && stream != &stdio_stderr) {
        free(stream);
    }
    return result;
}

size_t fread(void *pointer, size_t size, size_t count, FILE *stream) {
    if (pointer == 0 || stream == 0 || size == 0 || count == 0) {
        return 0;
    }
    size_t total = size * count;
    unsigned char *bytes = (unsigned char *)pointer;
    size_t done = 0;
    while (done < total) {
        ssize_t received = read(stream->fd, bytes + done, total - done);
        if (received < 0) {
            stream->error = 1;
            errno = EIO;
            break;
        }
        if (received == 0) {
            stream->eof = 1;
            break;
        }
        done += (size_t)received;
    }
    return done / size;
}

size_t fwrite(const void *pointer, size_t size, size_t count, FILE *stream) {
    if (pointer == 0 || stream == 0 || size == 0 || count == 0) {
        return 0;
    }
    size_t total = size * count;
    size_t written = stdio_write_all(stream->fd, pointer, total);
    if (written != total) {
        stream->error = 1;
        errno = EIO;
    }
    return written / size;
}

int fflush(FILE *stream) {
    (void)stream;
    return 0;
}

int fputs(const char *text, FILE *stream) {
    if (text == 0 || stream == 0) {
        return -1;
    }
    size_t length = 0;
    while (text[length] != 0) {
        length++;
    }
    return fwrite(text, 1, length, stream) == length ? 0 : -1;
}

int fputc(int character, FILE *stream) {
    unsigned char byte = (unsigned char)character;
    return fwrite(&byte, 1, 1, stream) == 1 ? character : -1;
}

int puts(const char *text) {
    if (fputs(text, stdout) < 0) {
        return -1;
    }
    return fputc('\n', stdout);
}

int putchar(int character) {
    return fputc(character, stdout);
}

int fgetc(FILE *stream) {
    if (stream == 0) {
        return EOF;
    }
    if (stream->ungetc != -1) {
        int character = stream->ungetc;
        stream->ungetc = -1;
        return character;
    }
    unsigned char character = 0;
    if (fread(&character, 1, 1, stream) != 1) {
        return EOF;
    }
    return (int)character;
}

int ungetc(int character, FILE *stream) {
    if (stream == 0 || character == EOF || stream->ungetc != -1) {
        return EOF;
    }
    stream->ungetc = (unsigned char)character;
    stream->eof = 0;
    return character;
}

char *fgets(char *buffer, int size, FILE *stream) {
    if (buffer == 0 || size <= 0 || stream == 0) {
        return 0;
    }
    int length = 0;
    while (length + 1 < size) {
        int character = fgetc(stream);
        if (character == EOF) {
            break;
        }
        buffer[length++] = (char)character;
        if (character == '\n') {
            break;
        }
    }
    if (length == 0 && size > 1) {
        return 0;
    }
    buffer[length] = 0;
    return buffer;
}

int fseek(FILE *stream, long offset, int whence) {
    if (stream == 0) {
        errno = EINVAL;
        return -1;
    }
    stream->ungetc = -1;
    stream->eof = 0;
    if (lseek(stream->fd, (off_t)offset, whence) < 0) {
        return -1;
    }
    return 0;
}

long ftell(FILE *stream) {
    if (stream == 0) {
        errno = EINVAL;
        return -1;
    }
    off_t position = lseek(stream->fd, 0, SEEK_CUR);
    if (position < 0) {
        return -1;
    }
    if (stream->ungetc != -1) {
        position--;
    }
    return (long)position;
}

void rewind(FILE *stream) {
    if (stream == 0) {
        return;
    }
    (void)fseek(stream, 0, SEEK_SET);
    stream->error = 0;
}

int feof(FILE *stream) {
    return stream == 0 ? 0 : stream->eof != 0;
}

int ferror(FILE *stream) {
    return stream == 0 ? 0 : stream->error != 0;
}

void clearerr(FILE *stream) {
    if (stream == 0) {
        return;
    }
    stream->error = 0;
    stream->eof = 0;
}

ssize_t getline(char **lineptr, size_t *size, FILE *stream) {
    if (lineptr == 0 || size == 0 || stream == 0) {
        errno = EINVAL;
        return -1;
    }
    if (*lineptr == 0 || *size == 0) {
        *size = 128;
        *lineptr = (char *)malloc(*size);
        if (*lineptr == 0) {
            errno = ENOMEM;
            return -1;
        }
    }
    size_t length = 0;
    for (;;) {
        int character = fgetc(stream);
        if (character == EOF) {
            if (length == 0) {
                return -1;
            }
            break;
        }
        if (length + 2 > *size) {
            size_t new_size = *size * 2;
            char *grown = (char *)realloc(*lineptr, new_size);
            if (grown == 0) {
                errno = ENOMEM;
                return -1;
            }
            *lineptr = grown;
            *size = new_size;
        }
        (*lineptr)[length++] = (char)character;
        if (character == '\n') {
            break;
        }
    }
    (*lineptr)[length] = 0;
    return (ssize_t)length;
}

char *strerror(int errnum) {
    switch (errnum) {
        case 0: return "Success";
        case EPERM: return "Operation not permitted";
        case ENOENT: return "No such file or directory";
        case ESRCH: return "No such process";
        case EINTR: return "Interrupted system call";
        case EIO: return "Input/output error";
        case EBADF: return "Bad file descriptor";
        case ECHILD: return "No child processes";
        case EAGAIN: return "Resource temporarily unavailable";
        case ENOMEM: return "Cannot allocate memory";
        case EACCES: return "Permission denied";
        case EFAULT: return "Bad address";
        case EBUSY: return "Device or resource busy";
        case EEXIST: return "File exists";
        case ENOTDIR: return "Not a directory";
        case EISDIR: return "Is a directory";
        case EINVAL: return "Invalid argument";
        case EMFILE: return "Too many open files";
        case ENOSPC: return "No space left on device";
        case ESPIPE: return "Illegal seek";
        case EPIPE: return "Broken pipe";
        case ERANGE: return "Numerical result out of range";
        case ENOSYS: return "Function not implemented";
        case ECONNRESET: return "Connection reset by peer";
        case ETIMEDOUT: return "Connection timed out";
        case ECONNREFUSED: return "Connection refused";
        default: return "Unknown error";
    }
}

void perror(const char *prefix) {
    if (prefix != 0 && prefix[0] != 0) {
        fprintf(stderr, "%s: %s\n", prefix, strerror(errno));
    } else {
        fprintf(stderr, "%s\n", strerror(errno));
    }
}

#define PTHREAD_MAX 4
#define PTHREAD_STACK_SIZE (16 * 1024)

struct pthread_slot {
    void *tcb_self;
    void *tcb_dtv;
    unsigned char tls_area[512];
    void *(*start)(void *);
    void *arg;
    void *result;
    volatile int done;
    int used;
    int errno_value;
    unsigned char pad[12];
    void *key_values[PTHREAD_KEYS_MAX];
    int detached;
    int reserved;
} __attribute__((aligned(16)));

static struct pthread_slot thread_slots[PTHREAD_MAX];
static unsigned char thread_stacks[PTHREAD_MAX][PTHREAD_STACK_SIZE]
    __attribute__((aligned(16)));
static struct pthread_slot main_thread;

struct pthread_key_slot {
    int used;
    void (*destructor)(void *);
};
static struct pthread_key_slot pthread_keys[PTHREAD_KEYS_MAX];

static unsigned long pthread_read_tpidr(void) {
    unsigned long value;
    __asm__ volatile("mrs %0, tpidr_el0" : "=r"(value));
    return value;
}

int *__errno_location(void) {
    unsigned long value = pthread_read_tpidr();
    if (value == 0) {
        return &main_thread.errno_value;
    }
    struct pthread_slot *slot = (struct pthread_slot *)value;
    return &slot->errno_value;
}

extern unsigned char __tdata_start[];
extern unsigned char __tdata_end[];
extern unsigned char __tbss_start[];
extern unsigned char __tbss_end[];

static void tls_initialize(struct pthread_slot *slot) {
    slot->tcb_self = (void *)slot;
    slot->tcb_dtv = 0;
    for (unsigned int i = 0; i < sizeof(slot->tls_area); i++) {
        slot->tls_area[i] = 0;
    }
    size_t bytes = (size_t)(__tdata_end - __tdata_start);
    if (bytes > sizeof(slot->tls_area)) {
        bytes = sizeof(slot->tls_area);
    }
    for (size_t i = 0; i < bytes; i++) {
        slot->tls_area[i] = __tdata_start[i];
    }
}

static void pthread_run_key_destructors(struct pthread_slot *slot) {
    for (int round = 0; round < 4; round++) {
        int called = 0;
        for (int key = 0; key < PTHREAD_KEYS_MAX; key++) {
            if (!pthread_keys[key].used || pthread_keys[key].destructor == 0 ||
                slot->key_values[key] == 0) {
                continue;
            }
            void *value = slot->key_values[key];
            slot->key_values[key] = 0;
            pthread_keys[key].destructor(value);
            called = 1;
        }
        if (!called) {
            break;
        }
    }
}

static void *pthread_trampoline(void *unused) {
    (void)unused;
    struct pthread_slot *slot = (struct pthread_slot *)pthread_read_tpidr();
    if (slot == 0 || slot->start == 0) {
        capax_thread_exit(1);
    }
    void *result = slot->start(slot->arg);
    slot->result = result;
    pthread_run_key_destructors(slot);
    slot->done = 1;
    capax_thread_exit(0);
    for (;;) {
    }
}

pthread_t pthread_self(void) {
    unsigned long value = pthread_read_tpidr();
    if (value == 0) {
        return (pthread_t)&main_thread;
    }
    return (pthread_t)value;
}

int pthread_create(pthread_t *thread, const void *attr,
                   void *(*start_routine)(void *), void *arg) {
    (void)attr;
    if (thread == 0 || start_routine == 0) {
        return -1;
    }
    for (int i = 0; i < PTHREAD_MAX; i++) {
        if (thread_slots[i].used && thread_slots[i].detached && thread_slots[i].done) {
            thread_slots[i].used = 0;
        }
    }
    int slot_index = -1;
    for (int i = 0; i < PTHREAD_MAX; i++) {
        if (!thread_slots[i].used) {
            slot_index = i;
            break;
        }
    }
    if (slot_index < 0) {
        return -1;
    }
    struct pthread_slot *slot = &thread_slots[slot_index];
    slot->start = start_routine;
    slot->arg = arg;
    slot->result = 0;
    slot->done = 0;
    slot->used = 1;
    slot->errno_value = 0;
    slot->detached = 0;
    for (int i = 0; i < PTHREAD_KEYS_MAX; i++) {
        slot->key_values[i] = 0;
    }
    tls_initialize(slot);
    unsigned long stack_top =
        (unsigned long)&thread_stacks[slot_index][PTHREAD_STACK_SIZE];
    if (capax_thread_create((unsigned long)pthread_trampoline, stack_top,
                            (unsigned long)slot) < 0) {
        slot->used = 0;
        return -1;
    }
    *thread = (pthread_t)slot;
    return 0;
}

int pthread_join(pthread_t thread, void **retval) {
    if (thread == 0) {
        return -1;
    }
    struct pthread_slot *slot = (struct pthread_slot *)thread;
    if (!slot->used || slot->detached) {
        return -1;
    }
    while (!slot->done) {
        usleep(1000);
    }
    if (retval != 0) {
        *retval = slot->result;
    }
    slot->used = 0;
    return 0;
}

int pthread_detach(pthread_t thread) {
    if (thread == 0) {
        return -1;
    }
    struct pthread_slot *slot = (struct pthread_slot *)thread;
    if (!slot->used || slot->detached) {
        return -1;
    }
    slot->detached = 1;
    return 0;
}

int pthread_equal(pthread_t first, pthread_t second) {
    return first == second;
}

void pthread_exit(void *retval) {
    struct pthread_slot *slot = (struct pthread_slot *)pthread_read_tpidr();
    if (slot != 0) {
        slot->result = retval;
        pthread_run_key_destructors(slot);
        slot->done = 1;
    }
    capax_thread_exit(0);
    for (;;) {
    }
}

int pthread_mutex_init(pthread_mutex_t *mutex, const void *attr) {
    (void)attr;
    if (mutex == 0) {
        return -1;
    }
    __atomic_store_n(&mutex->locked, 0, __ATOMIC_RELEASE);
    return 0;
}

int pthread_mutex_destroy(pthread_mutex_t *mutex) {
    return mutex == 0 ? -1 : 0;
}

int pthread_mutex_lock(pthread_mutex_t *mutex) {
    if (mutex == 0) {
        return -1;
    }
    while (__atomic_test_and_set(&mutex->locked, __ATOMIC_ACQUIRE)) {
        usleep(1000);
    }
    return 0;
}

int pthread_mutex_trylock(pthread_mutex_t *mutex) {
    if (mutex == 0) {
        return -1;
    }
    return __atomic_test_and_set(&mutex->locked, __ATOMIC_ACQUIRE) ? 1 : 0;
}

int pthread_mutex_unlock(pthread_mutex_t *mutex) {
    if (mutex == 0) {
        return -1;
    }
    __atomic_clear(&mutex->locked, __ATOMIC_RELEASE);
    return 0;
}

int pthread_cond_init(pthread_cond_t *condition, const void *attr) {
    (void)attr;
    if (condition == 0) {
        return -1;
    }
    __atomic_store_n(&condition->sequence, 0u, __ATOMIC_RELEASE);
    return 0;
}

int pthread_cond_destroy(pthread_cond_t *condition) {
    return condition == 0 ? -1 : 0;
}

int pthread_cond_wait(pthread_cond_t *condition, pthread_mutex_t *mutex) {
    if (condition == 0 || mutex == 0) {
        return -1;
    }
    unsigned int sequence = __atomic_load_n(&condition->sequence, __ATOMIC_ACQUIRE);
    pthread_mutex_unlock(mutex);
    while (__atomic_load_n(&condition->sequence, __ATOMIC_ACQUIRE) == sequence) {
        usleep(1000);
    }
    pthread_mutex_lock(mutex);
    return 0;
}

int pthread_cond_signal(pthread_cond_t *condition) {
    if (condition == 0) {
        return -1;
    }
    __atomic_add_fetch(&condition->sequence, 1u, __ATOMIC_RELEASE);
    return 0;
}

int pthread_cond_broadcast(pthread_cond_t *condition) {
    return pthread_cond_signal(condition);
}

int pthread_cond_timedwait(pthread_cond_t *condition, pthread_mutex_t *mutex,
                           const struct timespec *abstime) {
    if (condition == 0 || mutex == 0 || abstime == 0 || abstime->tv_sec < 0 ||
        abstime->tv_nsec < 0 || abstime->tv_nsec >= 1000000000L) {
        return -1;
    }
    unsigned int sequence = __atomic_load_n(&condition->sequence, __ATOMIC_ACQUIRE);
    pthread_mutex_unlock(mutex);
    int result = 0;
    while (__atomic_load_n(&condition->sequence, __ATOMIC_ACQUIRE) == sequence) {
        struct timespec now;
        if (clock_gettime(CLOCK_REALTIME, &now) != 0) {
            result = -1;
            break;
        }
        if (now.tv_sec > abstime->tv_sec ||
            (now.tv_sec == abstime->tv_sec && now.tv_nsec >= abstime->tv_nsec)) {
            result = ETIMEDOUT;
            break;
        }
        usleep(1000);
    }
    pthread_mutex_lock(mutex);
    return result;
}

int pthread_key_create(pthread_key_t *key, void (*destructor)(void *)) {
    if (key == 0) {
        return -1;
    }
    for (int index = 0; index < PTHREAD_KEYS_MAX; index++) {
        if (!pthread_keys[index].used) {
            pthread_keys[index].used = 1;
            pthread_keys[index].destructor = destructor;
            for (int slot = 0; slot < PTHREAD_MAX; slot++) {
                thread_slots[slot].key_values[index] = 0;
            }
            main_thread.key_values[index] = 0;
            *key = (pthread_key_t)index;
            return 0;
        }
    }
    return -1;
}

int pthread_key_delete(pthread_key_t key) {
    if (key >= PTHREAD_KEYS_MAX || !pthread_keys[key].used) {
        return -1;
    }
    pthread_keys[key].used = 0;
    pthread_keys[key].destructor = 0;
    return 0;
}

static struct pthread_slot *pthread_current_slot(void) {
    unsigned long value = pthread_read_tpidr();
    if (value == 0) {
        return &main_thread;
    }
    return (struct pthread_slot *)value;
}

void *pthread_getspecific(pthread_key_t key) {
    if (key >= PTHREAD_KEYS_MAX || !pthread_keys[key].used) {
        return 0;
    }
    return pthread_current_slot()->key_values[key];
}

int pthread_setspecific(pthread_key_t key, const void *value) {
    if (key >= PTHREAD_KEYS_MAX || !pthread_keys[key].used) {
        return -1;
    }
    pthread_current_slot()->key_values[key] = (void *)value;
    return 0;
}

void _exit(int status) {
    if (posix_registered) {
        struct message request;
        request.tag = MSG_POSIX_EXIT;
        request.len = 14;
        for (unsigned int i = 0; i < 14; i++) {
            request.words[i] = 0;
        }
        fill_client_ids(&request);
        endpoint_send_blocking(CAP_POSIX_REQUEST, &request);
    }
    syscall3(2, (unsigned long)status, 0, 0);
    for (;;) {
    }
}

int main(int argc, char **argv);

__attribute__((noreturn, section(".text._start"))) void _start(unsigned long argv_handle) {
    tls_initialize(&main_thread);
    main_thread.used = 1;
    main_thread.done = 1;
    capax_thread_tls_set((unsigned long)&main_thread);
    read_arguments(argv_handle);
    int code = main(argument_count, argument_pointers);
    _exit(code);
}
