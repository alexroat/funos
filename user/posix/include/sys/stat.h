#ifndef CAPAX_SYS_STAT_H
#define CAPAX_SYS_STAT_H

typedef unsigned int mode_t;
typedef unsigned long dev_t;
typedef unsigned long ino_t;
typedef unsigned long nlink_t;
typedef unsigned int uid_t;
typedef unsigned int gid_t;

#define S_IFMT 0170000
#define S_IFSOCK 0140000
#define S_IFREG 0100000
#define S_IFCHR 0020000
#define S_IFIFO 0010000
#define S_IFDIR 0040000
#define S_IFBLK 0060000

struct stat {
    dev_t st_dev;
    ino_t st_ino;
    mode_t st_mode;
    nlink_t st_nlink;
    uid_t st_uid;
    gid_t st_gid;
    long st_size;
    long st_blksize;
    long st_blocks;
};

int mkdir(const char *path, mode_t mode);
int stat(const char *path, struct stat *buffer);
int lstat(const char *path, struct stat *buffer);
int fstat(int fd, struct stat *buffer);

#endif
