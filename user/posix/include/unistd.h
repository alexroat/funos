#ifndef FUNOS_UNISTD_H
#define FUNOS_UNISTD_H

/* Minimal freestanding POSIX subset for funos user images. */
typedef unsigned long size_t;
typedef long ssize_t;
typedef long off_t;

ssize_t write(int fd, const void *buffer, size_t count);
void _exit(int status) __attribute__((noreturn));

#endif
