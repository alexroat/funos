#ifndef FUNOS_FCNTL_H
#define FUNOS_FCNTL_H

/* Values intentionally match the funos FS service flags. */
#define O_RDONLY 0
#define O_WRONLY 1
#define O_RDWR 2
#define O_ACCMODE 3
#define O_CREAT 0x40
#define O_TRUNC 0x200

int open(const char *path, int flags);

#endif
