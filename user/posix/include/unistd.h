#ifndef CAPAX_UNISTD_H
#define CAPAX_UNISTD_H

/* Minimal freestanding POSIX subset for capax user images. */
#include <stddef.h>
typedef long ssize_t;
typedef long off_t;
typedef int pid_t;

#define STDIN_FILENO 0
#define STDOUT_FILENO 1
#define STDERR_FILENO 2
#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2

ssize_t read(int fd, void *buffer, size_t count);
ssize_t write(int fd, const void *buffer, size_t count);
int close(int fd);
off_t lseek(int fd, off_t offset, int whence);
int pipe(int pipefd[2]);
int dup(int oldfd);
int dup2(int oldfd, int newfd);
pid_t fork(void);
pid_t getpid(void);
pid_t getppid(void);
int execv(const char *path, char *const argv[]);
int chdir(const char *path);
char *getcwd(char *buffer, size_t size);
int unlink(const char *path);
int rmdir(const char *path);
void _exit(int status) __attribute__((noreturn));
int usleep(unsigned long microseconds);
int brk(void *address);
void *sbrk(long increment);

#endif
