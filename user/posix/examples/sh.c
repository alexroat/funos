#include <dirent.h>
#include <fcntl.h>
#include <capax.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <signal.h>
#include <pthread.h>
#include <time.h>
#include <unistd.h>

static volatile unsigned long fork_memory_probe = 0;
static volatile unsigned upcall_bits = 0;

static void upcall_handler(unsigned bits) {
    upcall_bits = bits;
}

static volatile unsigned signal_seen = 0;
static volatile unsigned sigpipe_seen = 0;

static void sigpipe_handler(int signum) {
    if (signum == SIGPIPE) {
        sigpipe_seen = 1;
    }
}

static volatile unsigned long thread_value = 0;
static unsigned long thread_main_id = 0;

static void *thread_worker(void *argument) {
    if ((unsigned long)pthread_self() != thread_main_id) {
        thread_value = (unsigned long)argument;
    }
    return (void *)0x1234;
}

static void signal_handler(int signum) {
    if (signum == SIGUSR1) {
        signal_seen = 1;
    }
}

static void print_text(const char *text) {
    write(1, text, strlen(text));
}

static void print_decimal(long value) {
    char buffer[24];
    int length = 0;
    unsigned long number;
    if (value < 0) {
        write(1, "-", 1);
        number = (unsigned long)(-value);
    } else {
        number = (unsigned long)value;
    }
    do {
        buffer[length++] = (char)('0' + (number % 10));
        number /= 10;
    } while (number != 0);
    while (length > 0) {
        length--;
        write(1, &buffer[length], 1);
    }
}

static void command_error(const char *command) {
    print_text("capax-sh: ");
    print_text(command);
    print_text(": failed\n");
}

static int append_argument(char *buffer, size_t *length, size_t capacity,
                           const char *token, size_t token_length) {
    if (*length + token_length + 1 > capacity) {
        return 0;
    }
    for (size_t i = 0; i < token_length; i++) {
        buffer[*length + i] = token[i];
    }
    *length += token_length;
    buffer[*length] = 0;
    (*length)++;
    return 1;
}

static int append_tokens(char *buffer, size_t *length, size_t capacity, char *text) {
    while (*text != 0) {
        while (*text == ' ') {
            text++;
        }
        if (*text == 0) {
            break;
        }
        char *token = text;
        while (*text != 0 && *text != ' ') {
            text++;
        }
        if (!append_argument(buffer, length, capacity, token, (size_t)(text - token))) {
            return 0;
        }
    }
    return 1;
}

static long spawn_with_argv(const char *image, const char *stream, size_t length) {
    if (length == 0 || length > 7 * 52) {
        return -1;
    }
    long argv_handle = capax_setup_argv(stream, (unsigned long)length);
    if (argv_handle < 0) {
        return -1;
    }
    unsigned long caps[5] = {
        CAPAX_CAP_OUTPUT,
        CAPAX_CAP_INPUT,
        CAPAX_CAP_POSIX_REQUEST,
        CAPAX_CAP_POSIX_REPLY,
        (unsigned long)argv_handle,
    };
    long handle = capax_spawn_caps(image, caps, 5);
    if (handle < 0) {
        capax_release(argv_handle);
        return -1;
    }
    long status = capax_wait(handle);
    capax_release(handle);
    capax_release(argv_handle);
    return status;
}

static int stream_to_argv(char *stream, size_t length, char **argv, int maximum) {
    int count = 0;
    size_t position = 0;
    while (position < length) {
        if (count + 1 >= maximum) {
            return -1;
        }
        argv[count++] = stream + position;
        while (position < length && stream[position] != 0) {
            position++;
        }
        position++;
    }
    argv[count] = 0;
    return count > 0 ? count : -1;
}

static long spawn_redirected(const char *image, char *stream, size_t length,
                             const char *redirect) {
    int file = open(redirect, O_WRONLY | O_CREAT | O_TRUNC);
    if (file < 0) {
        return -1;
    }
    char *argv[8];
    if (stream_to_argv(stream, length, argv, 8) < 0) {
        close(file);
        return -1;
    }
    pid_t child = fork();
    if (child == 0) {
        if (dup2(file, STDOUT_FILENO) < 0) {
            _exit(9);
        }
        execv(image, argv);
        _exit(10);
    }
    if (child < 0) {
        close(file);
        return -1;
    }
    int status = 0;
    pid_t waited = waitpid(child, &status, 0);
    close(file);
    if (waited != child || !WIFEXITED(status)) {
        return -1;
    }
    return WEXITSTATUS(status);
}

static int build_utility_stream(char *segment, char *stream, size_t *length) {
    while (*segment == ' ') {
        segment++;
    }
    if (*segment == 0) {
        return 0;
    }
    char *arguments = segment;
    while (*arguments != 0 && *arguments != ' ') {
        arguments++;
    }
    if (*arguments == ' ') {
        *arguments = 0;
        arguments++;
        while (*arguments == ' ') {
            arguments++;
        }
    }
    *length = 0;
    if (!append_argument(stream, length, 256, "u", 1) ||
        !append_argument(stream, length, 256, segment, strlen(segment)) ||
        !append_tokens(stream, length, 256, arguments)) {
        return 0;
    }
    return 1;
}

static pid_t spawn_pipeline_child(char *stream, size_t length, int input_fd,
                                  int output_fd, int close_fd) {
    char *argv[8];
    pid_t child = fork();
    if (child == 0) {
        if (stream_to_argv(stream, length, argv, 8) < 0) {
            _exit(12);
        }
        if (input_fd >= 0 && dup2(input_fd, STDIN_FILENO) < 0) {
            _exit(13);
        }
        if (output_fd >= 0 && dup2(output_fd, STDOUT_FILENO) < 0) {
            _exit(14);
        }
        if (close_fd >= 0) {
            close(close_fd);
        }
        execv("u", argv);
        _exit(15);
    }
    return child;
}

static int run_pipeline(char *line) {
    char *bar = line;
    while (*bar != 0 && *bar != '|') {
        bar++;
    }
    if (*bar == 0) {
        return -1;
    }
    char *right = bar + 1;
    *bar = 0;
    char *second = right;
    while (*second != 0 && *second != '|') {
        second++;
    }
    if (*second == '|') {
        command_error("pipeline");
        return -1;
    }
    char *left_end = bar;
    while (left_end > line && (left_end[-1] == ' ' || left_end[-1] == '\t')) {
        left_end--;
    }
    *left_end = 0;
    while (*right == ' ') {
        right++;
    }
    char *right_end = right + strlen(right);
    while (right_end > right && (right_end[-1] == ' ' || right_end[-1] == '\t')) {
        right_end--;
    }
    *right_end = 0;
    if (*line == 0 || *right == 0) {
        command_error("pipeline");
        return -1;
    }
    char left_stream[256];
    char right_stream[256];
    size_t left_length = 0;
    size_t right_length = 0;
    if (!build_utility_stream(line, left_stream, &left_length) ||
        !build_utility_stream(right, right_stream, &right_length)) {
        command_error("pipeline");
        return -1;
    }
    int fds[2];
    if (pipe(fds) != 0) {
        command_error("pipeline");
        return -1;
    }
    pid_t left_child = spawn_pipeline_child(left_stream, left_length, -1,
                                            fds[1], fds[0]);
    pid_t right_child = spawn_pipeline_child(right_stream, right_length,
                                             fds[0], -1, fds[1]);
    close(fds[0]);
    close(fds[1]);
    if (left_child < 0 || right_child < 0) {
        command_error("pipeline");
        return -1;
    }
    int left_status = 0;
    int right_status = 0;
    pid_t waited_left = waitpid(left_child, &left_status, 0);
    pid_t waited_right = waitpid(right_child, &right_status, 0);
    if (waited_left != left_child || waited_right != right_child ||
        !WIFEXITED(left_status) || !WIFEXITED(right_status)) {
        command_error("pipeline");
        return -1;
    }
    return 0;
}

static void run_external(const char *command, char *arguments,
                         const char *redirect) {
    char argv_stream[256];
    size_t argv_length = 0;
    int ok = append_argument(argv_stream, &argv_length, sizeof(argv_stream), "u", 1);
    if (ok) {
        ok = append_argument(argv_stream, &argv_length, sizeof(argv_stream),
                             command, strlen(command));
    }
    if (ok) {
        ok = append_tokens(argv_stream, &argv_length, sizeof(argv_stream), arguments);
    }
    if (!ok) {
        command_error(command);
        return;
    }
    long status = redirect == 0
                      ? spawn_with_argv("u", argv_stream, argv_length)
                      : spawn_redirected("u", argv_stream, argv_length, redirect);
    if (status < 0) {
        command_error(command);
    }
}

static int run_builtin(const char *name, const char *arguments,
                       const char *redirect) {
    if (strcmp(name, "cd") == 0) {
        if (arguments[0] == 0 || chdir(arguments) != 0) {
            command_error("cd");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "run") == 0) {
        char *image = (char *)arguments;
        while (*image == ' ') {
            image++;
        }
        if (*image == 0) {
            command_error("run");
            return 1;
        }
        char *rest = image;
        while (*rest != 0 && *rest != ' ') {
            rest++;
        }
        if (*rest == ' ') {
            *rest = 0;
            rest++;
        }
        if (strlen(image) > 16) {
            command_error("run");
            return 1;
        }
        char argv_stream[256];
        size_t argv_length = 0;
        int ok = append_argument(argv_stream, &argv_length, sizeof(argv_stream),
                                 image, strlen(image));
        if (ok) {
            ok = append_tokens(argv_stream, &argv_length, sizeof(argv_stream), rest);
        }
        if (!ok) {
            command_error("run");
            return 1;
        }
        long status = redirect == 0
                           ? spawn_with_argv(image, argv_stream, argv_length)
                           : spawn_redirected(image, argv_stream, argv_length,
                                              redirect);
        if (status < 0) {
            command_error("run");
            return 1;
        }
        print_text("capax-sh: exit ");
        print_decimal(status);
        print_text("\n");
        return status == 0 ? 0 : 1;
    }
    if (strcmp(name, "shmemtest") == 0) {
        long shared_handle = capax_shared_create(1);
        if (shared_handle < 0) {
            command_error("shmemtest");
            return 1;
        }
        long shared_address = capax_shared_map(shared_handle);
        if (shared_address < 0) {
            capax_release(shared_handle);
            command_error("shmemtest");
            return 1;
        }
        volatile unsigned long *shared = (volatile unsigned long *)shared_address;
        shared[0] = 0x1111UL;
        pid_t child = fork();
        if (child == 0) {
            shared[0] = 0x2222UL;
            write(1, "capax-shmem: child wrote\n", 26);
            _exit(7);
        }
        if (child < 0) {
            capax_release(shared_handle);
            command_error("shmemtest");
            return 1;
        }
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        int shared_ok = shared[0] == 0x2222UL;
        capax_release(shared_handle);
        if (waited == child && shared_ok && WIFEXITED(status) &&
            WEXITSTATUS(status) == 7) {
            write(1, "capax-shmem: shared-ok\n", 24);
            return 0;
        }
        command_error("shmemtest");
        return 1;
    }
    if (strcmp(name, "exectest") == 0) {
        pid_t child = fork();
        if (child == 0) {
            static char *arguments[] = {"u", "echoargs", "exec", "ok", 0};
            execv("u", arguments);
            _exit(1);
        }
        if (child < 0) {
            command_error("exectest");
            return 1;
        }
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        if (waited == child && WIFEXITED(status) && WEXITSTATUS(status) == 0) {
            write(1, "capax-exec: ok\n", 15);
            return 0;
        }
        command_error("exectest");
        return 1;
    }
    if (strcmp(name, "forktest") == 0) {
        char start_cwd[64];
        if (getcwd(start_cwd, sizeof(start_cwd)) == 0) {
            command_error("forktest");
            return 1;
        }
        rmdir("/pdir");
        if (mkdir("/pdir", 0755) != 0) {
            command_error("forktest");
            return 1;
        }
        int marker = 123;
        fork_memory_probe = 0x11111111UL;
        pid_t self = getpid();
        pid_t child = fork();
        if (child == 0) {
            marker = 456;
            fork_memory_probe = 0x22222222UL;
            if (getppid() != self) {
                _exit(9);
            }
            char child_cwd[64];
            for (int i = 0; i < 64; i++) {
                if (chdir("/pdir") != 0 ||
                    getcwd(child_cwd, sizeof(child_cwd)) == 0 ||
                    strcmp(child_cwd, "/pdir") != 0) {
                    _exit(8);
                }
            }
            write(1, "capax-fork: child marker=456\n", 29);
            _exit(7);
        }
        if (child < 0 || self <= 0) {
            rmdir("/pdir");
            command_error("forktest");
            return 1;
        }
        int parent_reads = 1;
        char parent_cwd[64];
        for (int i = 0; i < 64; i++) {
            if (getcwd(parent_cwd, sizeof(parent_cwd)) == 0 ||
                strcmp(parent_cwd, start_cwd) != 0) {
                parent_reads = 0;
            }
        }
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        char after_cwd[64];
        int cwd_isolated = parent_reads && getcwd(after_cwd, sizeof(after_cwd)) != 0 &&
                           strcmp(start_cwd, after_cwd) == 0;
        rmdir("/pdir");
        if (marker == 123 && waited == child && self != child && cwd_isolated &&
            fork_memory_probe == 0x11111111UL &&
            WIFEXITED(status) && WEXITSTATUS(status) == 7) {
            write(1, "capax-fork: parent marker=123 status=7\n", 39);
            write(1, "capax-fork: cwd-ok\n", 18);
            write(1, "capax-fork: memory-ok\n", 23);
            return 0;
        }
        command_error("forktest");
        return 1;
    }
    if (strcmp(name, "upcalltest") == 0) {
        long handle = capax_fork();
        if (handle == 0) {
            upcall_bits = 0;
            if (capax_upcall_arm((unsigned long)upcall_handler,
                                 (unsigned long)capax_upcall_return, 0) != 0) {
                _exit(2);
            }
            while (upcall_bits == 0) {
            }
            _exit(upcall_bits == 1 ? 0 : 3);
        }
        if (handle < 0) {
            command_error("upcalltest");
            return 1;
        }
        long sent = capax_upcall_signal((unsigned long)handle, 1);
        long code = capax_wait(handle);
        capax_release(handle);
        if (sent == 0 && code == 0) {
            print_text("capax-upcall: ok\n");
            return 0;
        }
        command_error("upcalltest");
        return 1;
    }
    if (strcmp(name, "signaltest") == 0) {
        sigset_t blocked;
        if (signal(SIGUSR1, signal_handler) == SIG_ERR ||
            sigemptyset(&blocked) != 0 ||
            sigaddset(&blocked, SIGUSR1) != 0 ||
            sigprocmask(SIG_BLOCK, &blocked, 0) != 0) {
            command_error("signaltest");
            return 1;
        }
        signal_seen = 0;
        if (raise(SIGUSR1) != 0) {
            command_error("signaltest");
            return 1;
        }
        if (signal_seen != 0) {
            command_error("signaltest");
            return 1;
        }
        if (sigprocmask(SIG_UNBLOCK, &blocked, 0) != 0) {
            command_error("signaltest");
            return 1;
        }
        while (signal_seen == 0) {
        }
        print_text("capax-signal: ok\n");
        return 0;
    }
    if (strcmp(name, "killtest") == 0) {
        signal_seen = 0;
        if (signal(SIGUSR1, signal_handler) == SIG_ERR) {
            command_error("killtest");
            return 1;
        }
        pid_t child = fork();
        if (child == 0) {
            signal_seen = 0;
            if (getpid() <= 0) {
                _exit(6);
            }
            while (signal_seen == 0) {
            }
            _exit(signal_seen == 1 ? 0 : 5);
        }
        if (child < 0) {
            command_error("killtest");
            return 1;
        }
        int sent = kill(child, SIGUSR1);
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        if (sent == 0 && waited == child && WIFEXITED(status) &&
            WEXITSTATUS(status) == 0) {
            print_text("capax-kill: ok\n");
            return 0;
        }
        command_error("killtest");
        return 1;
    }
    if (strcmp(name, "redirtest") == 0) {
        int file = open("/redir.out", O_WRONLY | O_CREAT | O_TRUNC);
        if (file < 0) {
            command_error("redirtest");
            return 1;
        }
        pid_t child = fork();
        if (child == 0) {
            if (dup2(file, STDOUT_FILENO) < 0) {
                _exit(7);
            }
            static char *arguments[] = {"hello", 0};
            execv("hello", arguments);
            _exit(8);
        }
        if (child < 0) {
            close(file);
            command_error("redirtest");
            return 1;
        }
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        close(file);
        int fd = open("/redir.out", O_RDONLY);
        char buffer[128];
        ssize_t length = -1;
        if (fd >= 0) {
            length = read(fd, buffer, sizeof(buffer) - 1);
            close(fd);
        }
        if (waited == child && WIFEXITED(status) && WEXITSTATUS(status) == 0 &&
            length > 0) {
            buffer[length] = 0;
            if (strncmp(buffer, "capax-hello: hello from C", 25) == 0) {
                print_text("capax-redir: ok\n");
                unlink("/redir.out");
                return 0;
            }
        }
        command_error("redirtest");
        return 1;
    }
    if (strcmp(name, "pipetest") == 0) {
        int fds[2];
        if (pipe(fds) != 0) {
            command_error("pipetest");
            return 1;
        }
        pid_t child = fork();
        if (child == 0) {
            close(fds[0]);
            const char message[] = "capax-pipe";
            if (write(fds[1], message, 10) != 10) {
                _exit(3);
            }
            close(fds[1]);
            _exit(0);
        }
        if (child < 0) {
            close(fds[0]);
            close(fds[1]);
            command_error("pipetest");
            return 1;
        }
        char buffer[32];
        ssize_t length = read(fds[0], buffer, sizeof(buffer) - 1);
        int first_ok = length == 10 && strncmp(buffer, "capax-pipe", 10) == 0;
        close(fds[1]);
        ssize_t eof = read(fds[0], buffer, sizeof(buffer));
        close(fds[0]);
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        if (first_ok && eof == 0 && waited == child && WIFEXITED(status) &&
            WEXITSTATUS(status) == 0) {
            print_text("capax-pipe: ok\n");
            return 0;
        }
        command_error("pipetest");
        return 1;
    }
    if (strcmp(name, "threadtest") == 0) {
        thread_main_id = (unsigned long)pthread_self();
        thread_value = 0;
        pthread_t thread;
        void *result = 0;
        if (pthread_create(&thread, 0, thread_worker, (void *)0x5678) != 0 ||
            pthread_join(thread, &result) != 0) {
            command_error("threadtest");
            return 1;
        }
        if (thread_value == 0x5678 && result == (void *)0x1234) {
            print_text("capax-thread: ok\n");
            return 0;
        }
        command_error("threadtest");
        return 1;
    }
    if (strcmp(name, "sigpipetest") == 0) {
        sigpipe_seen = 0;
        if (signal(SIGPIPE, sigpipe_handler) == SIG_ERR) {
            command_error("sigpipetest");
            return 1;
        }
        int fds[2];
        if (pipe(fds) != 0 || close(fds[0]) != 0) {
            command_error("sigpipetest");
            return 1;
        }
        ssize_t written = write(fds[1], "x", 1);
        close(fds[1]);
        if (written == -1) {
            while (sigpipe_seen == 0) {
                usleep(1000);
            }
            if (sigpipe_seen != 0) {
                print_text("capax-sigpipe: ok\n");
                return 0;
            }
        }
        command_error("sigpipetest");
        return 1;
    }
    if (strcmp(name, "execsigtest") == 0) {
        if (signal(SIGUSR1, signal_handler) == SIG_ERR) {
            command_error("execsigtest");
            return 1;
        }
        pid_t child = fork();
        if (child == 0) {
            static char *arguments[] = {"hello", "sig", 0};
            execv("hello", arguments);
            _exit(1);
        }
        if (child < 0) {
            command_error("execsigtest");
            return 1;
        }
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        if (waited == child && WIFEXITED(status) && WEXITSTATUS(status) == 138) {
            print_text("capax-execsig: ok\n");
            return 0;
        }
        command_error("execsigtest");
        return 1;
    }
    if (strcmp(name, "exit") == 0) {
        return 0;
    }
    return -1;
}

static int shell_exit(const char *name) {
    return strcmp(name, "exit") == 0;
}

int main(void) {
    const char help[] =
        "capax-sh builtins: help cd run shmemtest forktest exectest upcalltest signaltest killtest redirtest pipetest threadtest sigpipetest execsigtest exit; utilities: echo pwd ls cat mkdir rmdir rm echoargs true false; redirection: run <image> > <path>, <utility> > <path>; pipeline: <utility> | <utility>\n";
    print_text("capax-sh: ready\n");
    char line[128];
    for (;;) {
        print_text("capax-sh> ");
        ssize_t length = read(0, line, sizeof(line) - 1);
        if (length <= 0) {
            return 1;
        }
        while (length > 0 && (line[length - 1] == '\n' || line[length - 1] == '\r')) {
            length--;
        }
        line[length] = 0;
        char *pipeline = line;
        while (*pipeline != 0 && *pipeline != '|') {
            pipeline++;
        }
        if (*pipeline == '|') {
            run_pipeline(line);
            continue;
        }
        char *command = line;
        char *redirect = 0;
        char *redirection = line;
        while (*redirection != 0 && *redirection != '>') {
            redirection++;
        }
        if (*redirection == '>') {
            *redirection = 0;
            redirect = redirection + 1;
            while (*redirect == ' ') {
                redirect++;
            }
            char *tail = redirect + strlen(redirect);
            while (tail > redirect && (tail[-1] == ' ' || tail[-1] == '\t')) {
                tail--;
            }
            *tail = 0;
            if (*redirect == 0) {
                command_error("redirection");
                continue;
            }
        }
        while (*command == ' ') {
            command++;
        }
        if (*command == 0) {
            continue;
        }
        if (strcmp(command, "help") == 0) {
            print_text(help);
            continue;
        }
        if (shell_exit(command)) {
            return 0;
        }
        char *arguments = command;
        while (*arguments != 0 && *arguments != ' ') {
            arguments++;
        }
        if (*arguments == ' ') {
            *arguments = 0;
            arguments++;
            while (*arguments == ' ') {
                arguments++;
            }
        }
        int result = run_builtin(command, arguments, redirect);
        if (result == -1) {
            run_external(command, arguments, redirect);
        }
    }
}
