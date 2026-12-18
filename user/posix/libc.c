/*
 * Minimal C runtime and POSIX file wrappers for funos arm64 user processes.
 *
 * Bootstrap contract used by the native shell loader for a child:
 *   cap 0: console/terminal output endpoint
 *   cap 1: FS request endpoint
 *   cap 2: FS reply endpoint
 *   cap 3: shared page capability (map with syscall 0x1a)
 *
 * The local file table maps application fds 3.. to service-local FS fds.
 * This is a source-level bring-up runtime, not a complete POSIX process
 * environment; the POSIX personality server will own per-process fds/stdio
 * later.
 */
#include <fcntl.h>
#include <unistd.h>

struct message {
    unsigned int tag;
    unsigned int len;
    unsigned int words[14];
};

#define FS_PATH_OFFSET 2048
#define MSG_FS_OPEN 35
#define MSG_FS_FD 36
#define MSG_FS_CLOSE 37
#define MSG_FS_READ_FD 38
#define MSG_FS_WRITE_FD 39
#define MSG_FS_DATA 24
#define MSG_FS_DONE 25
#define CAP_OUTPUT 0x8001u
#define CAP_FS_REQUEST 0x8002u
#define CAP_FS_REPLY 0x8003u
#define CAP_SHARED 0x8004u
#define MAX_FILES 16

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

static unsigned char *fs_shared_page;
static int fs_shared_attempted;
static int file_service_fd[MAX_FILES];
static unsigned char file_used[MAX_FILES];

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

static int attach_shared_page(void) {
    if (fs_shared_page != 0) {
        return 0;
    }
    if (fs_shared_attempted) {
        return -1;
    }
    fs_shared_attempted = 1;
    long mapped = syscall3(0x1a, CAP_SHARED, 0, 0);
    if (mapped <= 0) {
        return -1;
    }
    fs_shared_page = (unsigned char *)mapped;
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

static int allocate_file_slot(int service_fd) {
    for (int i = 0; i < MAX_FILES; i++) {
        if (!file_used[i]) {
            file_used[i] = 1;
            file_service_fd[i] = service_fd;
            return 3 + i;
        }
    }
    return -1;
}

static int service_fd_for(int fd) {
    if (fd < 3 || fd >= 3 + MAX_FILES) {
        return -1;
    }
    if (!file_used[fd - 3]) {
        return -1;
    }
    return file_service_fd[fd - 3];
}

static int fs_wait_done(void) {
    struct message reply;
    if (endpoint_recv_blocking(CAP_FS_REPLY, &reply) < 0) {
        return -1;
    }
    if (reply.tag != MSG_FS_DONE || reply.words[0] != 0) {
        return -1;
    }
    return 0;
}

int open(const char *path, int flags) {
    if (attach_shared_page() < 0) {
        return -1;
    }
    size_t length = string_length(path);
    if (length == 0 || length > 255) {
        return -1;
    }
    for (size_t i = 0; i < length; i++) {
        fs_shared_page[FS_PATH_OFFSET + i] = (unsigned char)path[i];
    }
    struct message request;
    request.tag = MSG_FS_OPEN;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)length;
    request.words[1] = (unsigned int)flags;
    if (endpoint_send_blocking(CAP_FS_REQUEST, &request) < 0) {
        return -1;
    }
    struct message reply;
    if (endpoint_recv_blocking(CAP_FS_REPLY, &reply) < 0) {
        return -1;
    }
    if (reply.tag != MSG_FS_FD || reply.words[0] != 0) {
        return -1;
    }
    int fd = allocate_file_slot((int)reply.words[1]);
    if (fd < 0) {
        struct message close_request;
        close_request.tag = MSG_FS_CLOSE;
        close_request.len = 1;
        for (unsigned int i = 0; i < 14; i++) {
            close_request.words[i] = 0;
        }
        close_request.words[0] = reply.words[1];
        endpoint_send_blocking(CAP_FS_REQUEST, &close_request);
        fs_wait_done();
    }
    return fd;
}

ssize_t read(int fd, void *buffer, size_t count) {
    int service_fd = service_fd_for(fd);
    if (service_fd < 0) {
        return -1;
    }
    if (count == 0) {
        return 0;
    }
    if (count > 512) {
        count = 512;
    }
    if (attach_shared_page() < 0) {
        return -1;
    }
    struct message request;
    request.tag = MSG_FS_READ_FD;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)service_fd;
    request.words[1] = (unsigned int)count;
    if (endpoint_send_blocking(CAP_FS_REQUEST, &request) < 0) {
        return -1;
    }
    size_t received = 0;
    int have_data = 0;
    for (;;) {
        struct message reply;
        if (endpoint_recv_blocking(CAP_FS_REPLY, &reply) < 0) {
            return -1;
        }
        if (reply.tag == MSG_FS_DATA) {
            size_t available = reply.words[0];
            if (available > count) {
                available = count;
            }
            for (size_t i = 0; i < available; i++) {
                ((unsigned char *)buffer)[i] = fs_shared_page[i];
            }
            received = available;
            have_data = 1;
        } else if (reply.tag == MSG_FS_DONE) {
            if (reply.words[0] != 0) {
                return -1;
            }
            if (!have_data) {
                return 0;
            }
            return (ssize_t)received;
        } else {
            return -1;
        }
    }
}

ssize_t write(int fd, const void *buffer, size_t count) {
    if (fd == STDOUT_FILENO || fd == STDERR_FILENO) {
        return console_write(buffer, count);
    }
    int service_fd = service_fd_for(fd);
    if (service_fd < 0) {
        return -1;
    }
    if (count > 512) {
        count = 512;
    }
    if (attach_shared_page() < 0) {
        return -1;
    }
    for (size_t i = 0; i < count; i++) {
        fs_shared_page[i] = ((const unsigned char *)buffer)[i];
    }
    struct message request;
    request.tag = MSG_FS_WRITE_FD;
    request.len = 2;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)service_fd;
    request.words[1] = (unsigned int)count;
    if (endpoint_send_blocking(CAP_FS_REQUEST, &request) < 0) {
        return -1;
    }
    if (fs_wait_done() < 0) {
        return -1;
    }
    return (ssize_t)count;
}

int close(int fd) {
    int service_fd = service_fd_for(fd);
    if (service_fd < 0) {
        return -1;
    }
    struct message request;
    request.tag = MSG_FS_CLOSE;
    request.len = 1;
    for (unsigned int i = 0; i < 14; i++) {
        request.words[i] = 0;
    }
    request.words[0] = (unsigned int)service_fd;
    if (endpoint_send_blocking(CAP_FS_REQUEST, &request) < 0) {
        return -1;
    }
    if (fs_wait_done() < 0) {
        return -1;
    }
    file_used[fd - 3] = 0;
    return 0;
}

void _exit(int status) {
    for (int i = 0; i < MAX_FILES; i++) {
        if (file_used[i]) {
            close(3 + i);
        }
    }
    syscall3(2, (unsigned long)status, 0, 0);
    for (;;) {
    }
}

int main(void);

__attribute__((noreturn, section(".text._start"))) void _start(void) {
    int code = main();
    _exit(code);
}
