#ifndef CAPAX_TIME_H
#define CAPAX_TIME_H

#include <stddef.h>

typedef long time_t;
typedef int clockid_t;

struct timespec {
    time_t tv_sec;
    long tv_nsec;
};

#define CLOCK_REALTIME 0
#define CLOCK_MONOTONIC 1

int clock_gettime(clockid_t clock_id, struct timespec *time);
int nanosleep(const struct timespec *request, struct timespec *remaining);
unsigned int sleep(unsigned int seconds);
int usleep(unsigned long microseconds);

#endif
