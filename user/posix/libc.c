/*
 * Minimal C runtime and POSIX file wrappers for funos arm64 user processes.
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
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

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
#define CAP_OUTPUT 0x8001u
#define CAP_INPUT 0x8002u
#define CAP_POSIX_REQUEST 0x8003u
#define CAP_POSIX_REPLY 0x8004u
#define MAX_PATH 48
#define MAX_WRITE 48
#define MAX_READ 52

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

static size_t string_length(const char *text) {
    size_t length = 0;
    while (text[length] != 0) {
        length++;
    }
    return length;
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

static int send_path_done(unsigned int tag, const char *path) {
    size_t length = string_length(path);
    if (length == 0 || length > MAX_PATH) {
        return -1;
    }
    struct message request;
    request.tag = tag;
    request.len = 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)length;
    request.words[1] = 0;
    for (size_t i = 0; i < length; i++) {
        request.words[2 + i / 4] |=
            ((unsigned int)(unsigned char)path[i]) << ((i % 4) * 8);
    }
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_POSIX_REPLY, &reply) < 0) {
        return -1;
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
    struct message request;
    request.tag = MSG_POSIX_GETCWD;
    request.len = 0;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return 0;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_POSIX_REPLY, &reply) < 0) {
        return 0;
    }
    if (reply.tag != MSG_POSIX_DATA) {
        return 0;
    }
    size_t length = reply.words[0];
    if (length >= size || length > MAX_READ) {
        return 0;
    }
    for (size_t i = 0; i < length; i++) {
        buffer[i] = (char)((reply.words[1 + i / 4] >> ((i % 4) * 8)) & 0xff);
    }
    buffer[length] = 0;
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

int open(const char *path, int flags) {
    size_t length = string_length(path);
    if (length == 0 || length > MAX_PATH) {
        return -1;
    }
    struct message request;
    request.tag = MSG_POSIX_OPEN;
    request.len = 2 + (unsigned int)((length + 3) / 4);
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)length;
    request.words[1] = (unsigned int)flags;
    for (size_t i = 0; i < length; i++) {
        request.words[2 + i / 4] |=
            ((unsigned int)(unsigned char)path[i]) << ((i % 4) * 8);
    }
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_POSIX_REPLY, &reply) < 0) {
        return -1;
    }
    if (reply.tag != MSG_POSIX_FD || reply.words[0] != 0) {
        return -1;
    }
    return (int)reply.words[1];
}

ssize_t read(int fd, void *buffer, size_t count) {
    if (fd == STDIN_FILENO) {
        if (count == 0) {
            return 0;
        }
        return console_read(buffer, count);
    }
    if (fd < 3) {
        return -1;
    }
    if (count == 0) {
        return 0;
    }
    if (count > MAX_READ) {
        count = MAX_READ;
    }
    struct message request;
    request.tag = MSG_POSIX_READ;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    request.words[1] = (unsigned int)count;
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_POSIX_REPLY, &reply) < 0) {
        return -1;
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
    if (fd == STDOUT_FILENO || fd == STDERR_FILENO) {
        return console_write(buffer, count);
    }
    if (fd < 3) {
        return -1;
    }
    if (count > MAX_WRITE) {
        count = MAX_WRITE;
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
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_POSIX_REPLY, &reply) < 0) {
        return -1;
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
    struct message request;
    request.tag = MSG_POSIX_CLOSE;
    request.len = 1;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)fd;
    if (endpoint_send_blocking(CAP_POSIX_REQUEST, &request) < 0) {
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_POSIX_REPLY, &reply) < 0) {
        return -1;
    }
    if (reply.tag != MSG_POSIX_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

void _exit(int status) {
    syscall3(2, (unsigned long)status, 0, 0);
    for (;;) {
    }
}

int main(void);

__attribute__((noreturn, section(".text._start"))) void _start(void) {
    int code = main();
    _exit(code);
}
