#include <dirent.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

static volatile int portcheck_signal;
static int portcheck_thread_seen;

static void portcheck_signal_handler(int signum) {
    (void)signum;
    portcheck_signal = 1;
}

static void *portcheck_thread_main(void *argument) {
    (void)argument;
    portcheck_thread_seen = 42;
    return (void *)(long)7;
}

int main(int argc, char **argv) {
    int failures = 0;
    printf("capax-portcheck: start argc=%d\n", argc);
    if (argc > 1) {
        printf("capax-portcheck: argv1=%s\n", argv[1]);
    }
    if (setenv("PORTCHECK_ENV", "set", 1) != 0 ||
        getenv("PORTCHECK_ENV") == 0 ||
        strcmp(getenv("PORTCHECK_ENV"), "set") != 0 ||
        unsetenv("PORTCHECK_ENV") != 0) {
        failures++;
    } else {
        printf("capax-portcheck: env ok\n");
    }
    char *text = (char *)malloc(64);
    if (text == 0) {
        failures++;
    } else {
        snprintf(text, 64, "%s-%d", "capax", 2027);
        if (strcmp(text, "capax-2027") != 0) {
            failures++;
        }
        free(text);
    }
    const char payload[] = "portable\n";
    int file = open("/portcheck.tmp", O_WRONLY | O_CREAT | O_TRUNC);
    if (file < 0) {
        failures++;
    } else {
        if (write(file, payload, sizeof(payload) - 1) != (ssize_t)(sizeof(payload) - 1)) {
            failures++;
        }
        close(file);
    }
    struct stat info;
    if (stat("/portcheck.tmp", &info) != 0 ||
        info.st_size != (long)(sizeof(payload) - 1)) {
        failures++;
    }
    int listed = 0;
    DIR *directory = opendir("/");
    if (directory == 0) {
        failures++;
    } else {
        struct dirent *entry;
        while ((entry = readdir(directory)) != 0) {
            if (strcmp(entry->d_name, "portcheck.tmp") == 0) {
                listed = 1;
            }
        }
        closedir(directory);
    }
    if (!listed) {
        failures++;
    }
    char data[32];
    ssize_t got = -1;
    file = open("/portcheck.tmp", O_RDONLY);
    if (file >= 0) {
        got = read(file, data, sizeof(data));
        close(file);
    }
    if (got != (ssize_t)(sizeof(payload) - 1) ||
        memcmp(data, payload, sizeof(payload) - 1) != 0) {
        failures++;
    }
    unlink("/portcheck.tmp");
    char cwd[128];
    if (getcwd(cwd, sizeof(cwd)) == 0) {
        failures++;
    } else {
        printf("capax-portcheck: cwd=%s\n", cwd);
    }
    if (failures == 0) {
        printf("capax-portcheck: file/dir ok\n");
    }
    portcheck_signal = 0;
    if (signal(SIGUSR1, portcheck_signal_handler) == SIG_ERR ||
        raise(SIGUSR1) != 0 || portcheck_signal != 1) {
        failures++;
    } else {
        printf("capax-portcheck: signal ok\n");
    }
    int descriptors[2];
    if (pipe(descriptors) != 0) {
        failures++;
    } else {
        pid_t child = fork();
        if (child == 0) {
            close(descriptors[0]);
            write(descriptors[1], "child", 5);
            close(descriptors[1]);
            _exit(7);
        }
        if (child < 0) {
            failures++;
            close(descriptors[0]);
            close(descriptors[1]);
        } else {
            close(descriptors[1]);
            char message[8];
            ssize_t count = read(descriptors[0], message, sizeof(message) - 1);
            close(descriptors[0]);
            int status = 0;
            pid_t waited = waitpid(child, &status, 0);
            if (count != 5 || memcmp(message, "child", 5) != 0 ||
                waited != child || !WIFEXITED(status) ||
                WEXITSTATUS(status) != 7) {
                failures++;
            } else {
                printf("capax-portcheck: fork/pipe ok\n");
            }
        }
    }
    pthread_t thread;
    void *thread_result = 0;
    if (pthread_create(&thread, 0, portcheck_thread_main, 0) != 0 ||
        pthread_join(thread, &thread_result) != 0 ||
        portcheck_thread_seen != 42 || (long)thread_result != 7) {
        failures++;
    } else {
        printf("capax-portcheck: pthread ok\n");
    }
    if (getpid() <= 0) {
        failures++;
    }
    if (failures == 0) {
        printf("capax-portcheck: ok\n");
    } else {
        printf("capax-portcheck: failed %d\n", failures);
    }
    return failures == 0 ? 0 : 1;
}
