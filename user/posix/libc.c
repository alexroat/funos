/*
 * Minimal C runtime for funos user processes (arm64 native ABI).
 *
 * The process bootstrap contract gives the child:
 *   cap 0: console/terminal output endpoint
 *   cap 1: console/terminal input endpoint
 *
 * write(1|2,...) builds the native MSG_OUTPUT message and sends it to cap 0.
 * This is the first libc step; POSIX file descriptors, a process server and
 * file I/O arrive with the POSIX personality layer.
 */
#include <unistd.h>

struct message {
    unsigned int tag;
    unsigned int len;
    unsigned int words[14];
};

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

void _exit(int status) {
    syscall3(2, (unsigned long)status, 0, 0);
    for (;;) {
    }
}

ssize_t write(int fd, const void *buffer, size_t count) {
    const unsigned char *bytes = (const unsigned char *)buffer;
    size_t done = 0;
    if (fd != 1 && fd != 2) {
        return -1;
    }
    while (done < count) {
        size_t chunk = count - done;
        if (chunk > 52) {
            chunk = 52;
        }
        struct message message;
        message.tag = 1; /* MSG_OUTPUT */
        message.len = 1 + (unsigned int)((chunk + 3) / 4);
        for (unsigned int i = 0; i < 14; i++) {
            message.words[i] = 0;
        }
        message.words[0] = (unsigned int)chunk;
        for (size_t i = 0; i < chunk; i++) {
            message.words[1 + i / 4] |=
                ((unsigned int)bytes[done + i]) << ((i % 4) * 8);
        }
        long result;
        do {
            result = syscall3(0x13, 0x8001, (unsigned long)&message, 1);
        } while (result == -8); /* ERROR_WOULD_BLOCK */
        if (result < 0) {
            return -1;
        }
        done += chunk;
    }
    return (ssize_t)done;
}

int main(void);

__attribute__((noreturn, section(".text._start"))) void _start(void) {
    int code = main();
    _exit(code);
}
