#include <time.h>
#include <unistd.h>

int main(void) {
    const char ok[] = "capax-timer: ok\n";
    const char failed_clock[] = "capax-timer: clock failed\n";
    const char failed_sleep[] = "capax-timer: sleep failed\n";
    const char failed_elapsed[] = "capax-timer: elapsed out of range\n";
    struct timespec start;
    struct timespec end;
    struct timespec request;
    if (clock_gettime(CLOCK_MONOTONIC, &start) != 0) {
        write(2, failed_clock, sizeof(failed_clock) - 1);
        return 1;
    }
    request.tv_sec = 0;
    request.tv_nsec = 150000000L;
    if (nanosleep(&request, 0) != 0) {
        write(2, failed_sleep, sizeof(failed_sleep) - 1);
        return 1;
    }
    if (clock_gettime(CLOCK_MONOTONIC, &end) != 0) {
        write(2, failed_clock, sizeof(failed_clock) - 1);
        return 1;
    }
    long elapsed = (end.tv_sec - start.tv_sec) * 1000L +
                   (end.tv_nsec - start.tv_nsec) / 1000000L;
    if (elapsed < 140L || elapsed > 2000L) {
        write(2, failed_elapsed, sizeof(failed_elapsed) - 1);
        return 1;
    }
    write(1, ok, sizeof(ok) - 1);
    return 0;
}
