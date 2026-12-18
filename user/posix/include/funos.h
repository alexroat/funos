#ifndef FUNOS_H
#define FUNOS_H

#include <stddef.h>

#define FUNOS_CAP_OUTPUT 0x8001u
#define FUNOS_CAP_INPUT 0x8002u
#define FUNOS_CAP_POSIX_REQUEST 0x8003u
#define FUNOS_CAP_POSIX_REPLY 0x8004u

long funos_spawn(const char *name, unsigned long cap0, unsigned long cap1,
                 unsigned long cap2, unsigned long cap3);
long funos_wait(long handle);
long funos_release(long handle);

#endif
