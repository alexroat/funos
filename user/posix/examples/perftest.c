#include <capax.h>
#include <fcntl.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define MAX_SAMPLES 256
#define OP_COUNT 11

#ifndef PERF_QUICK
#define FILE_LOOPS 100
#define SOCKET_LOOPS 100
#define FORK_LOOPS 32
#else
#define FILE_LOOPS 5
#define SOCKET_LOOPS 5
#define FORK_LOOPS 3
#endif

enum {
    OP_GETPID,
    OP_GETPPID,
    OP_CLOCK,
    OP_OPEN,
    OP_READ,
    OP_WRITE,
    OP_CLOSE,
    OP_SOCKET,
    OP_FORK,
    OP_WAIT,
    OP_OVERHEAD
};

static unsigned long long samples[OP_COUNT][MAX_SAMPLES];
static unsigned int sample_count[OP_COUNT];
static unsigned long long counter_freq;
static unsigned long long timer_overhead;

static void write_text(const char *text) {
    unsigned long length = 0;
    while (text[length] != 0) {
        length++;
    }
    write(1, text, (size_t)length);
}

static void write_u64(unsigned long long value) {
    char buffer[24];
    unsigned int index = 0;
    if (value == 0) {
        write(1, "0", 1);
        return;
    }
    while (value != 0) {
        buffer[index++] = (char)('0' + (value % 10ULL));
        value /= 10ULL;
    }
    while (index > 0) {
        index--;
        write(1, &buffer[index], 1);
    }
}

static unsigned long long stamp(void) {
    return (unsigned long long)capax_counter();
}

static void record(int operation, unsigned long long value) {
    if (sample_count[operation] < MAX_SAMPLES) {
        samples[operation][sample_count[operation]] = value;
        sample_count[operation]++;
    }
}

static void sort_samples(int operation, unsigned int count) {
    unsigned int i;
    for (i = 1; i < count; i++) {
        unsigned long long value = samples[operation][i];
        unsigned int j = i;
        while (j > 0 && samples[operation][j - 1] > value) {
            samples[operation][j] = samples[operation][j - 1];
            j--;
        }
        samples[operation][j] = value;
    }
}

static void report(const char *name, int operation) {
    unsigned int count = sample_count[operation];
    if (count == 0) {
        return;
    }
    for (unsigned int i = 0; i < count; i++) {
        if (samples[operation][i] > timer_overhead) {
            samples[operation][i] -= timer_overhead;
        } else {
            samples[operation][i] = 0;
        }
    }
    sort_samples(operation, count);
    unsigned int p50_index = (count * 50U) / 100U;
    unsigned int p99_index = (count * 99U) / 100U;
    if (p50_index >= count) {
        p50_index = count - 1U;
    }
    if (p99_index >= count) {
        p99_index = count - 1U;
    }
    unsigned long long p50 = samples[operation][p50_index];
    unsigned long long p99 = samples[operation][p99_index];
    write_text("capax-perf: ");
    write_text(name);
    write_text(" n=");
    write_u64(count);
    write_text(" p50=");
    if (counter_freq != 0) {
        write_u64((p50 * 1000000000ULL) / counter_freq);
        write_text("ns");
    } else {
        write_u64(p50);
        write_text("ticks");
    }
    write_text(" p99=");
    if (counter_freq != 0) {
        write_u64((p99 * 1000000000ULL) / counter_freq);
        write_text("ns");
    } else {
        write_u64(p99);
        write_text("ticks");
    }
    write_text("\n");
}

static int fail(const char *message) {
    unsigned long length = 0;
    while (message[length] != 0) {
        length++;
    }
    write(2, message, (size_t)length);
    return 1;
}

int main(void) {
    const char path[] = "/perf-file";
    const char payload[] = "perf";
    char buffer[16];

    counter_freq = (unsigned long long)capax_counter_freq();
    write_text("capax-perf: counter_freq=");
    write_u64(counter_freq);
    write_text(counter_freq == 0 ? " (unknown)\n" : "\n");

    for (unsigned int i = 0; i < 64; i++) {
        unsigned long long start = stamp();
        unsigned long long end = stamp();
        record(OP_OVERHEAD, end - start);
    }
    sort_samples(OP_OVERHEAD, sample_count[OP_OVERHEAD]);
    timer_overhead = samples[OP_OVERHEAD][sample_count[OP_OVERHEAD] / 2];
    write_text("capax-perf: timer_overhead=");
    write_u64(timer_overhead);
    write_text(" ticks\n");

    for (unsigned int i = 0; i < 200; i++) {
        unsigned long long start = stamp();
        (void)getpid();
        unsigned long long end = stamp();
        record(OP_GETPID, end - start);
    }
    for (unsigned int i = 0; i < 200; i++) {
        unsigned long long start = stamp();
        (void)getppid();
        unsigned long long end = stamp();
        record(OP_GETPPID, end - start);
    }
    for (unsigned int i = 0; i < 200; i++) {
        struct timespec now;
        unsigned long long start = stamp();
        (void)clock_gettime(CLOCK_MONOTONIC, &now);
        unsigned long long end = stamp();
        record(OP_CLOCK, end - start);
    }

    int setup = open(path, O_WRONLY | O_CREAT | O_TRUNC);
    if (setup < 0) {
        return fail("capax-perf: setup open failed\n");
    }
    (void)write(setup, payload, 4);
    (void)close(setup);

    for (unsigned int i = 0; i < FILE_LOOPS; i++) {
        unsigned long long start = stamp();
        int fd = open(path, O_RDONLY);
        unsigned long long end = stamp();
        if (fd >= 0) {
            (void)close(fd);
            record(OP_OPEN, end - start);
        }
    }
    for (unsigned int i = 0; i < FILE_LOOPS; i++) {
        int fd = open(path, O_RDONLY);
        if (fd < 0) {
            return fail("capax-perf: read open failed\n");
        }
        unsigned long long start = stamp();
        (void)read(fd, buffer, 4);
        unsigned long long end = stamp();
        record(OP_READ, end - start);
        (void)close(fd);
    }
    for (unsigned int i = 0; i < FILE_LOOPS; i++) {
        int fd = open(path, O_WRONLY | O_CREAT);
        if (fd < 0) {
            return fail("capax-perf: write open failed\n");
        }
        unsigned long long start = stamp();
        (void)write(fd, payload, 4);
        unsigned long long end = stamp();
        record(OP_WRITE, end - start);
        (void)close(fd);
    }
    for (unsigned int i = 0; i < FILE_LOOPS; i++) {
        int fd = open(path, O_RDONLY);
        if (fd < 0) {
            return fail("capax-perf: close open failed\n");
        }
        unsigned long long start = stamp();
        (void)close(fd);
        unsigned long long end = stamp();
        record(OP_CLOSE, end - start);
    }
    for (unsigned int i = 0; i < SOCKET_LOOPS; i++) {
        unsigned long long start = stamp();
        int fd = socket(AF_INET, SOCK_STREAM, 0);
        unsigned long long end = stamp();
        if (fd < 0) {
            return fail("capax-perf: socket failed\n");
        }
        (void)close(fd);
        record(OP_SOCKET, end - start);
    }
    for (unsigned int i = 0; i < FORK_LOOPS; i++) {
        int status = 0;
        unsigned long long start = stamp();
        long child = fork();
        unsigned long long end = stamp();
        if (child == 0) {
            _exit(0);
        }
        if (child < 0) {
            return fail("capax-perf: fork failed\n");
        }
        record(OP_FORK, end - start);
        start = stamp();
        (void)waitpid((pid_t)child, &status, 0);
        end = stamp();
        record(OP_WAIT, end - start);
    }

    report("getpid", OP_GETPID);
    report("getppid", OP_GETPPID);
    report("clock_gettime", OP_CLOCK);
    report("open", OP_OPEN);
    report("read", OP_READ);
    report("write", OP_WRITE);
    report("close", OP_CLOSE);
    report("socket", OP_SOCKET);
    report("fork", OP_FORK);
    report("waitpid", OP_WAIT);
    write_text("capax-perf: done\n");
    return 0;
}
