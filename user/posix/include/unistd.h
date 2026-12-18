#ifndef FUNOS_UNISTD_H
#define FUNOS_UNISTD_H

/* Minimal freestanding POSIX subset for funos user images. */
typedef unsigned long size_t;
typedef long ssize_t;
typedef long off_t;

#define STDIN_FILENO 0
#define STDOUT_FILENO 1
#define STDERR_FILENO 2

ssize_t read(int fd, void *buffer, size_t count);
ssize_t write(int fd, const void *buffer, size_t count);
int close(int fd);
int chdir(const char *path);
char *getcwd(char *buffer, size_t size);
int unlink(const char *path);
int rmdir(const char *path);
void _exit(int status) __attribute__((noreturn));

#endif
