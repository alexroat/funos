#ifndef FUNOS_H
#define FUNOS_H

#include <stddef.h>

#define FUNOS_CAP_OUTPUT 0x8001u
#define FUNOS_CAP_INPUT 0x8002u
#define FUNOS_CAP_POSIX_REQUEST 0x8003u
#define FUNOS_CAP_POSIX_REPLY 0x8004u
#define FUNOS_CAP_ARGV 0x8005u

long funos_spawn(const char *name, unsigned long cap0, unsigned long cap1,
                 unsigned long cap2, unsigned long cap3);
long funos_wait(long handle);
long funos_release(long handle);
long funos_spawn_caps(const char *name, const unsigned long *caps, unsigned long count);
long funos_setup_argv(const char *stream, unsigned long length);
long funos_fork(void);
long funos_process_pid(long handle);
long funos_getpid(void);
long funos_getppid(void);
long funos_shared_create(long pages);
long funos_shared_map(long handle);

#endif
