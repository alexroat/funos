#include <dirent.h>
#include <fcntl.h>
#include <capax.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <signal.h>
#include <poll.h>
#include <sys/select.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <pthread.h>
#include <stdlib.h>
#include <stdio.h>
#include <errno.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <time.h>
#include <unistd.h>

static volatile unsigned long fork_memory_probe = 0;
static volatile unsigned upcall_bits = 0;
static int shell_last_status;
static int shell_exit_requested;
static int shell_redirect_append;
static int shell_loop_depth;
static int shell_break_requested;
static int shell_continue_requested;
#define MAX_POSITIONAL 16
#define MAX_POSITIONAL_LENGTH 96
static char shell_program_name[MAX_POSITIONAL_LENGTH] = "capax-sh";
static char shell_positional[MAX_POSITIONAL][MAX_POSITIONAL_LENGTH];
static int shell_positional_count;
#define MAX_ASSIGNMENTS 8
#define MAX_ASSIGNMENT_NAME 64
#define MAX_ASSIGNMENT_VALUE 512
#define MAX_FUNCTIONS 8
#define MAX_FUNCTION_NAME 32
#define MAX_FUNCTION_BODY 2048
struct shell_function {
    char name[MAX_FUNCTION_NAME];
    char body[MAX_FUNCTION_BODY];
    int used;
};
static struct shell_function shell_functions[MAX_FUNCTIONS];
static int shell_function_depth;
static int shell_return_requested;
static int shell_return_status;
static int shell_substitution_depth;
static int execute_text(const char *text);

static int shell_has_function(const char *name) {
    for (int index = 0; index < MAX_FUNCTIONS; index++) {
        if (shell_functions[index].used &&
            strcmp(shell_functions[index].name, name) == 0) {
            return 1;
        }
    }
    return 0;
}

static void upcall_handler(unsigned bits) {
    upcall_bits = bits;
}

static volatile unsigned signal_seen = 0;
static volatile unsigned sigpipe_seen = 0;
static volatile unsigned sigchld_seen = 0;

static void sigchld_handler(int signum) {
    if (signum == SIGCHLD) {
        sigchld_seen = 1;
    }
}

static void sigpipe_handler(int signum) {
    if (signum == SIGPIPE) {
        sigpipe_seen = 1;
    }
}

static volatile unsigned long thread_value = 0;
static unsigned long thread_main_id = 0;
static __thread int tls_probe = 7;
static __thread int tls_bss_probe;
static pthread_mutex_t thread_mutex = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t thread_cond = PTHREAD_COND_INITIALIZER;
static volatile unsigned long thread_counter = 0;
static volatile int thread_cond_ready = 0;
static volatile int thread_cond_seen = 0;
static pthread_key_t pthread_test_key;
static volatile int pthread_key_destructed = 0;
static volatile int pthread_key_worker_ok = 0;
static volatile int pthread_detach_done = 0;

static void pthread_value_destructor(void *value) {
    if (value == (void *)0x5678) {
        pthread_key_destructed = 1;
    }
}

static void *pthread_value_worker(void *argument) {
    (void)argument;
    if (pthread_setspecific(pthread_test_key, (void *)0x5678) == 0 &&
        pthread_getspecific(pthread_test_key) == (void *)0x5678) {
        pthread_key_worker_ok = 1;
    }
    return (void *)0x1111;
}

static void *pthread_detach_worker(void *argument) {
    (void)argument;
    pthread_detach_done = 1;
    return (void *)0x2222;
}

static void *thread_mutex_worker(void *argument) {
    (void)argument;
    for (int i = 0; i < 10; i++) {
        pthread_mutex_lock(&thread_mutex);
        thread_counter++;
        pthread_mutex_unlock(&thread_mutex);
    }
    return (void *)0x4321;
}

static void *thread_cond_worker(void *argument) {
    (void)argument;
    pthread_mutex_lock(&thread_mutex);
    thread_cond_ready = 1;
    while (!thread_cond_seen) {
        pthread_cond_wait(&thread_cond, &thread_mutex);
    }
    pthread_mutex_unlock(&thread_mutex);
    return (void *)0x8765;
}

static void *thread_worker(void *argument) {
    errno = 123;
    if (tls_probe != 7 || tls_bss_probe != 0) {
        thread_value = 0;
    } else if ((unsigned long)pthread_self() != thread_main_id) {
        thread_value = (unsigned long)argument;
    }
    tls_probe = 22;
    tls_bss_probe = 33;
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


#define SHELL_ESCAPE 0x01
#define SHELL_EMPTY 0x02

static int shell_name_start(char character) {
    return character == '_' || (character >= 'A' && character <= 'Z') ||
           (character >= 'a' && character <= 'z');
}

static int shell_name_character(char character) {
    return shell_name_start(character) || (character >= '0' && character <= '9');
}

static int shell_syntax_character(unsigned char character) {
    return character == SHELL_ESCAPE || character == SHELL_EMPTY || character == '|' ||
           character == '>' || character == '<' || character == ';' ||
           character == '&';
}

static int shell_special_character(unsigned char character) {
    return shell_syntax_character(character) || character == ' ' ||
           character == '\t' || character == '*' || character == '?' ||
           character == '[';
}

static char *shell_skip_separators(char *text) {
    while (*text == ' ' || *text == '\t') {
        text++;
    }
    return text;
}

static char *shell_find_unescaped(char *text, char needle) {
    while (*text != 0) {
        if (*text == SHELL_ESCAPE && text[1] != 0) {
            text += 2;
            continue;
        }
        if (*text == SHELL_EMPTY) {
            text++;
            continue;
        }
        if (*text == needle) {
            return text;
        }
        text++;
    }
    return 0;
}

static char *shell_find_separator(char *text) {
    while (*text != 0) {
        if (*text == SHELL_ESCAPE && text[1] != 0) {
            text += 2;
            continue;
        }
        if (*text == SHELL_EMPTY) {
            text++;
            continue;
        }
        if (*text == ' ' || *text == '\t') {
            return text;
        }
        text++;
    }
    return text;
}

static void shell_trim_trailing_separators(char *text) {
    char *read = text;
    char *last = text;
    while (*read != 0) {
        if (*read == SHELL_ESCAPE && read[1] != 0) {
            read += 2;
            last = read;
        } else if (*read == SHELL_EMPTY) {
            read++;
            last = read;
        } else if (*read == ' ' || *read == '\t') {
            read++;
        } else {
            read++;
            last = read;
        }
    }
    *last = 0;
}

static void shell_decode_in_place(char *text) {
    char *read = text;
    char *write = text;
    while (*read != 0) {
        if (*read == SHELL_ESCAPE) {
            read++;
            if (*read != 0) {
                *write++ = *read++;
            }
        } else if (*read == SHELL_EMPTY) {
            read++;
        } else {
            *write++ = *read++;
        }
    }
    *write = 0;
}

static int shell_decode_word(const char *text, char *output, size_t capacity) {
    size_t length = 0;
    const char *read = text;
    while (*read != 0) {
        if (*read == SHELL_ESCAPE) {
            read++;
            if (*read == 0) {
                break;
            }
            if (length + 1 >= capacity) {
                return 0;
            }
            output[length++] = *read++;
        } else if (*read == SHELL_EMPTY) {
            read++;
        } else {
            if (length + 1 >= capacity) {
                return 0;
            }
            output[length++] = *read++;
        }
    }
    if (length >= capacity) {
        return 0;
    }
    output[length] = 0;
    return 1;
}

static int shell_append_byte(char *output, size_t *length, size_t capacity,
                             unsigned char byte) {
    if (*length + 1 >= capacity) {
        return 0;
    }
    output[(*length)++] = (char)byte;
    return 1;
}

static int shell_append_protected(char *output, size_t *length, size_t capacity,
                                  unsigned char byte, int protect_all) {
    int protect = protect_all ? shell_special_character(byte)
                              : shell_syntax_character(byte);
    if (protect && !shell_append_byte(output, length, capacity, SHELL_ESCAPE)) {
        return 0;
    }
    return shell_append_byte(output, length, capacity, byte);
}

static int shell_append_value(const char *value, char *output, size_t *length,
                              size_t capacity, int protect_all) {
    for (size_t index = 0; value[index] != 0; index++) {
        if (!shell_append_protected(output, length, capacity,
                                    (unsigned char)value[index], protect_all)) {
            return 0;
        }
    }
    return 1;
}

static int shell_append_decimal(int value, char *output, size_t *length,
                                size_t capacity, int protect_all) {
    char digits[16];
    int used = 0;
    unsigned int number = value < 0 ? 0u : (unsigned int)value;
    do {
        digits[used++] = (char)('0' + (number % 10));
        number /= 10;
    } while (number != 0);
    while (used > 0) {
        used--;
        if (!shell_append_protected(output, length, capacity, (unsigned char)digits[used],
                                    protect_all)) {
            return 0;
        }
    }
    return 1;
}

static int shell_append_positional_list(char *output, size_t *length,
                                       size_t capacity, int protect_all, int at) {
    for (int index = 0; index < shell_positional_count; index++) {
        if (index > 0) {
            if (protect_all && !at) {
                if (!shell_append_value(" ", output, length, capacity, protect_all)) {
                    return 0;
                }
            } else if (!shell_append_byte(output, length, capacity, ' ')) {
                return 0;
            }
        }
        if (!shell_append_value(shell_positional[index], output, length,
                                capacity, protect_all)) {
            return 0;
        }
    }
    return 1;
}

static int shell_parse_assignment_word(const char *word, char *name,
                                        size_t name_capacity, char *value,
                                        size_t value_capacity) {
    const char *cursor = word;
    if (!shell_name_start(*cursor)) {
        return 0;
    }
    size_t name_length = 0;
    while (shell_name_character(*cursor)) {
        if (name_length + 1 >= name_capacity) {
            return 0;
        }
        name[name_length++] = *cursor++;
    }
    if (*cursor != '=' || name_length == 0) {
        return 0;
    }
    name[name_length] = 0;
    cursor++;
    size_t value_length = strlen(cursor);
    if (value_length + 1 > value_capacity) {
        return -1;
    }
    memcpy(value, cursor, value_length + 1);
    return 1;
}

static void shell_restore_temporary_assignments(char names[][MAX_ASSIGNMENT_NAME],
                                                 char **saved, int count) {
    for (int index = count - 1; index >= 0; index--) {
        if (saved[index] != 0) {
            setenv(names[index], saved[index], 1);
            free(saved[index]);
            saved[index] = 0;
        } else {
            unsetenv(names[index]);
        }
    }
}

static int shell_apply_temporary_assignments(char names[][MAX_ASSIGNMENT_NAME],
                                              const char values[][MAX_ASSIGNMENT_VALUE],
                                              int count, char **saved) {
    for (int index = 0; index < count; index++) {
        saved[index] = 0;
        const char *old = getenv(names[index]);
        if (old != 0) {
            size_t length = strlen(old);
            char *copy = (char *)malloc(length + 1);
            if (copy == 0) {
                shell_restore_temporary_assignments(names, saved, index);
                return 0;
            }
            memcpy(copy, old, length + 1);
            saved[index] = copy;
        }
        if (setenv(names[index], values[index], 1) != 0) {
            shell_restore_temporary_assignments(names, saved, index + 1);
            saved[index] = 0;
            return 0;
        }
    }
    return 1;
}

static int shell_capture_command(const char *command, char *output,
                                 size_t *length, size_t capacity,
                                 int protect_all) {
    if (shell_substitution_depth >= 4) {
        return 0;
    }
    int descriptors[2];
    if (pipe(descriptors) != 0) {
        return 0;
    }
    pid_t child = fork();
    if (child < 0) {
        close(descriptors[0]);
        close(descriptors[1]);
        return 0;
    }
    if (child == 0) {
        close(descriptors[0]);
        if (dup2(descriptors[1], STDOUT_FILENO) < 0) {
            _exit(126);
        }
        close(descriptors[1]);
        shell_substitution_depth++;
        int status = execute_text(command);
        _exit(status & 0xff);
    }
    close(descriptors[1]);
    char buffer[1024];
    size_t captured = 0;
    for (;;) {
        char chunk[128];
        ssize_t count = read(descriptors[0], chunk, sizeof(chunk));
        if (count < 0) {
            close(descriptors[0]);
            waitpid(child, 0, 0);
            return 0;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t index = 0; index < count; index++) {
            if (captured < sizeof(buffer)) {
                buffer[captured++] = chunk[index];
            }
        }
    }
    close(descriptors[0]);
    waitpid(child, 0, 0);
    while (captured > 0 &&
           (buffer[captured - 1] == '\n' || buffer[captured - 1] == '\r')) {
        captured--;
    }
    for (size_t index = 0; index < captured; index++) {
        unsigned char byte = (unsigned char)buffer[index];
        if (byte == 0) {
            break;
        }
        if (!protect_all && byte == '\n') {
            byte = ' ';
        }
        if (!shell_append_protected(output, length, capacity, byte, protect_all)) {
            return 0;
        }
    }
    return 1;
}

static int shell_expand_variable(const char *input, size_t *position, char *output,
                                 size_t *length, size_t capacity, int protect_all) {
    size_t next = *position + 1;
    char name[96];
    size_t name_length = 0;
    if (input[next] == '(') {
        char command[512];
        size_t command_length = 0;
        size_t cursor = next + 1;
        int depth = 1;
        int quote = 0;
        while (input[cursor] != 0) {
            char character = input[cursor];
            int advance = 1;
            if (quote == 1) {
                if (character == '\'') {
                    quote = 0;
                }
            } else if (quote == 2) {
                if (character == '\\' && input[cursor + 1] != 0) {
                    advance = 2;
                } else if (character == '"') {
                    quote = 0;
                }
            } else {
                if (character == '\'') {
                    quote = 1;
                } else if (character == '"') {
                    quote = 2;
                } else if (character == '\\' && input[cursor + 1] != 0) {
                    advance = 2;
                } else if (character == '(') {
                    depth++;
                } else if (character == ')') {
                    depth--;
                    if (depth == 0) {
                        break;
                    }
                }
            }
            for (int index = 0; index < advance; index++) {
                if (command_length + 1 >= sizeof(command) ||
                    input[cursor + index] == 0) {
                    return 0;
                }
                command[command_length++] = input[cursor + index];
            }
            cursor += (size_t)advance;
        }
        if (input[cursor] != ')' || quote != 0 || command_length == 0) {
            return 0;
        }
        command[command_length] = 0;
        *position = cursor + 1;
        return shell_capture_command(command, output, length, capacity, protect_all);
    }
    if (input[next] == '?') {
        if (!shell_append_decimal(shell_last_status, output, length, capacity, protect_all)) {
            return 0;
        }
        *position = next + 1;
        return 1;
    }
    if (input[next] == '{' && input[next + 1] == '?' && input[next + 2] == '}') {
        if (!shell_append_decimal(shell_last_status, output, length, capacity, protect_all)) {
            return 0;
        }
        *position = next + 3;
        return 1;
    }
    if (input[next] == '#') {
        if (!shell_append_decimal(shell_positional_count, output, length, capacity, protect_all)) {
            return 0;
        }
        *position = next + 1;
        return 1;
    }
    if (input[next] == '*' || input[next] == '@') {
        if (!shell_append_positional_list(output, length, capacity, protect_all,
                                          input[next] == '@')) {
            return 0;
        }
        *position = next + 1;
        return 1;
    }
    if (input[next] >= '0' && input[next] <= '9') {
        int index = input[next] - '0';
        const char *value = 0;
        if (index == 0) {
            value = shell_program_name;
        } else if (index <= shell_positional_count) {
            value = shell_positional[index - 1];
        }
        if (value != 0 && !shell_append_value(value, output, length, capacity, protect_all)) {
            return 0;
        }
        *position = next + 1;
        return 1;
    }
    if (input[next] == '{' && input[next + 1] == '#' && input[next + 2] == '}') {
        if (!shell_append_decimal(shell_positional_count, output, length, capacity, protect_all)) {
            return 0;
        }
        *position = next + 3;
        return 1;
    }
    if (input[next] == '{' && input[next + 1] >= '0' && input[next + 1] <= '9' &&
        input[next + 2] == '}') {
        int index = input[next + 1] - '0';
        const char *value = 0;
        if (index == 0) {
            value = shell_program_name;
        } else if (index <= shell_positional_count) {
            value = shell_positional[index - 1];
        }
        if (value != 0 && !shell_append_value(value, output, length, capacity, protect_all)) {
            return 0;
        }
        *position = next + 3;
        return 1;
    }
    if (input[next] == '{' && (input[next + 1] == '*' || input[next + 1] == '@') &&
        input[next + 2] == '}') {
        if (!shell_append_positional_list(output, length, capacity, protect_all,
                                          input[next + 1] == '@')) {
            return 0;
        }
        *position = next + 3;
        return 1;
    }
    if (input[next] == '{') {
        next++;
        while (input[next] != 0 && input[next] != '}') {
            if (name_length + 1 >= sizeof(name) || !shell_name_character(input[next])) {
                return 0;
            }
            name[name_length++] = input[next++];
        }
        if (input[next] != '}' || name_length == 0) {
            return 0;
        }
        next++;
    } else if (shell_name_start(input[next])) {
        while (shell_name_character(input[next])) {
            if (name_length + 1 >= sizeof(name)) {
                return 0;
            }
            name[name_length++] = input[next++];
        }
    } else {
        *position = next;
        return shell_append_protected(output, length, capacity, '$', protect_all);
    }
    name[name_length] = 0;
    const char *value = getenv(name);
    if (value != 0 && !shell_append_value(value, output, length, capacity, protect_all)) {
        return 0;
    }
    *position = next;
    return 1;
}

static int append_argument(char *buffer, size_t *length, size_t capacity,
                           const char *token, size_t token_length) {
    if (*length + token_length + 1 > capacity) {
        return 0;
    }
    size_t index = 0;
    while (index < token_length) {
        unsigned char byte;
        if (token[index] == SHELL_ESCAPE) {
            index++;
            if (index >= token_length) {
                break;
            }
            byte = (unsigned char)token[index++];
        } else if (token[index] == SHELL_EMPTY) {
            index++;
            continue;
        } else {
            byte = (unsigned char)token[index++];
        }
        buffer[(*length)++] = (char)byte;
    }
    buffer[*length] = 0;
    (*length)++;
    return 1;
}

static int append_tokens(char *buffer, size_t *length, size_t capacity, char *text) {
    while (*text != 0) {
        text = shell_skip_separators(text);
        if (*text == 0) {
            break;
        }
        char *token = text;
        while (*text != 0) {
            if (*text == SHELL_ESCAPE && text[1] != 0) {
                text += 2;
                continue;
            }
            if (*text == SHELL_EMPTY) {
                text++;
                continue;
            }
            if (*text == ' ' || *text == '	') {
                break;
            }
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
                             const char *output, const char *input) {
    int input_file = -1;
    int output_file = -1;
    if (input != 0) {
        input_file = open(input, O_RDONLY);
        if (input_file < 0) {
            return -1;
        }
    }
    if (output != 0) {
        int output_flags = O_WRONLY | O_CREAT |
                           (shell_redirect_append ? O_APPEND : O_TRUNC);
        output_file = open(output, output_flags);
        if (output_file < 0) {
            if (input_file >= 0) {
                close(input_file);
            }
            return -1;
        }
    }
    char *argv[8];
    if (stream_to_argv(stream, length, argv, 8) < 0) {
        if (input_file >= 0) {
            close(input_file);
        }
        if (output_file >= 0) {
            close(output_file);
        }
        return -1;
    }
    pid_t child = fork();
    if (child == 0) {
        if (input_file >= 0 && dup2(input_file, STDIN_FILENO) < 0) {
            _exit(9);
        }
        if (output_file >= 0 && dup2(output_file, STDOUT_FILENO) < 0) {
            _exit(10);
        }
        execv(image, argv);
        _exit(11);
    }
    if (child < 0) {
        if (input_file >= 0) {
            close(input_file);
        }
        if (output_file >= 0) {
            close(output_file);
        }
        return -1;
    }
    int status = 0;
    pid_t waited = waitpid(child, &status, 0);
    if (input_file >= 0) {
        close(input_file);
    }
    if (output_file >= 0) {
        close(output_file);
    }
    if (waited != child || !WIFEXITED(status)) {
        return -1;
    }
    return WEXITSTATUS(status);
}

static int build_utility_stream(char *segment, char *stream, size_t *length) {
    segment = shell_skip_separators(segment);
    if (*segment == 0) {
        return 0;
    }
    char *arguments = shell_find_separator(segment);
    if (*arguments != 0) {
        *arguments = 0;
        arguments = shell_skip_separators(arguments + 1);
    }
    *length = 0;
    if (!append_argument(stream, length, 256, "u", 1) ||
        !append_argument(stream, length, 256, segment, strlen(segment)) ||
        !append_tokens(stream, length, 256, arguments)) {
        return 0;
    }
    return 1;
}

#define MAX_PIPELINE_STAGES 4
#define MAX_COMMAND_SEGMENTS 32

static pid_t spawn_pipeline_child(char *stream, size_t length, int stage,
                                  int stages, int fds[MAX_PIPELINE_STAGES - 1][2],
                                  const char *redirect, int append,
                                  const char *input) {
    pid_t child = fork();
    if (child == 0) {
        char *argv[8];
        if (stream_to_argv(stream, length, argv, 8) < 0) {
            _exit(11);
        }
        for (int j = 0; j < stages - 1; j++) {
            if (j == stage - 1) {
                close(fds[j][1]);
            } else if (j == stage) {
                close(fds[j][0]);
            } else {
                close(fds[j][0]);
                close(fds[j][1]);
            }
        }
        if (stage > 0 && dup2(fds[stage - 1][0], STDIN_FILENO) < 0) {
            _exit(12);
        }
        if (stage < stages - 1 && dup2(fds[stage][1], STDOUT_FILENO) < 0) {
            _exit(13);
        }
        if (input != 0) {
            int descriptor = open(input, O_RDONLY);
            if (descriptor < 0) {
                _exit(15);
            }
            if (dup2(descriptor, STDIN_FILENO) < 0) {
                _exit(16);
            }
            close(descriptor);
        }
        if (redirect != 0) {
            int flags = O_WRONLY | O_CREAT | (append ? O_APPEND : O_TRUNC);
            int descriptor = open(redirect, flags);
            if (descriptor < 0) {
                _exit(17);
            }
            if (dup2(descriptor, STDOUT_FILENO) < 0) {
                _exit(18);
            }
            close(descriptor);
        }
        execv("u", argv);
        _exit(14);
    }
    return child;
}

static int run_pipeline(char *line) {
    char *segments[MAX_PIPELINE_STAGES];
    int stages = 0;
    char *cursor = line;
    while (1) {
        if (stages >= MAX_PIPELINE_STAGES) {
            command_error("pipeline");
            return -1;
        }
        segments[stages++] = cursor;
        char *bar = shell_find_unescaped(cursor, '|');
        if (bar != 0) {
            *bar = 0;
            cursor = bar + 1;
        } else {
            break;
        }
    }
    if (stages < 2) {
        command_error("pipeline");
        return -1;
    }
    char *redirects[MAX_PIPELINE_STAGES];
    char *inputs[MAX_PIPELINE_STAGES];
    int appends[MAX_PIPELINE_STAGES];
    for (int i = 0; i < stages; i++) {
        redirects[i] = 0;
        inputs[i] = 0;
        appends[i] = 0;
        char *start = shell_skip_separators(segments[i]);
        shell_trim_trailing_separators(start);
        segments[i] = start;
        char *redirection = shell_find_unescaped(start, '>');
        if (redirection != 0) {
            int append = redirection[1] == '>';
            *redirection = 0;
            if (append) {
                redirection[1] = 0;
            }
            char *path = shell_skip_separators(redirection + (append ? 2 : 1));
            shell_trim_trailing_separators(path);
            if (*path == 0) {
                command_error("pipeline");
                return -1;
            }
            shell_decode_in_place(path);
            redirects[i] = path;
            appends[i] = append;
        }
        char *input_marker = shell_find_unescaped(start, '<');
        if (input_marker != 0) {
            *input_marker = 0;
            char *path = shell_skip_separators(input_marker + 1);
            shell_trim_trailing_separators(path);
            if (*path == 0) {
                command_error("pipeline");
                return -1;
            }
            shell_decode_in_place(path);
            inputs[i] = path;
        }
        segments[i] = shell_skip_separators(start);
        shell_trim_trailing_separators(segments[i]);
        if (*segments[i] == 0) {
            command_error("pipeline");
            return -1;
        }
    }
    char streams[MAX_PIPELINE_STAGES][256];
    size_t lengths[MAX_PIPELINE_STAGES];
    for (int i = 0; i < stages; i++) {
        lengths[i] = 0;
        if (!build_utility_stream(segments[i], streams[i], &lengths[i])) {
            command_error("pipeline");
            return -1;
        }
    }
    int fds[MAX_PIPELINE_STAGES - 1][2];
    for (int i = 0; i < stages - 1; i++) {
        if (pipe(fds[i]) != 0) {
            for (int j = 0; j < i; j++) {
                close(fds[j][0]);
                close(fds[j][1]);
            }
            command_error("pipeline");
            return -1;
        }
    }
    pid_t children[MAX_PIPELINE_STAGES];
    int started = 0;
    for (int i = 0; i < stages; i++) {
        children[i] = spawn_pipeline_child(streams[i], lengths[i], i, stages, fds,
                                           redirects[i], appends[i], inputs[i]);
        if (children[i] < 0) {
            break;
        }
        started++;
    }
    for (int i = 0; i < stages - 1; i++) {
        close(fds[i][0]);
        close(fds[i][1]);
    }
    if (started != stages) {
        command_error("pipeline");
        return -1;
    }
    int ok = 1;
    for (int i = 0; i < stages; i++) {
        int status = 0;
        pid_t waited = waitpid(children[i], &status, 0);
        if (waited != children[i] || !WIFEXITED(status)) {
            ok = 0;
        }
    }
    return ok ? 0 : -1;
}

static int run_external(const char *command, char *arguments,
                        const char *redirect, const char *input) {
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
        return 1;
    }
    long status = (redirect == 0 && input == 0)
                      ? spawn_with_argv("u", argv_stream, argv_length)
                      : spawn_redirected("u", argv_stream, argv_length, redirect, input);
    if (status < 0) {
        command_error(command);
        return 1;
    }
    return (int)(status & 0xff);
}

static int execute_text(const char *text);
static int shell_call_function(const char *name, const char *arguments,
                               const char *redirect, const char *input);
static int shell_run_file(const char *path, const char *label);

static int shell_make_directories(const char *path) {
    char buffer[256];
    size_t length = strlen(path);
    if (length == 0 || length >= sizeof(buffer)) {
        return -1;
    }
    for (size_t index = 0; index <= length; index++) {
        buffer[index] = path[index];
    }
    for (size_t index = 1; index <= length; index++) {
        if (buffer[index] == '/' || buffer[index] == 0) {
            char saved = buffer[index];
            buffer[index] = 0;
            if (buffer[0] != 0) {
                if (mkdir(buffer, 0755) != 0) {
                    struct stat info;
                    if (stat(buffer, &info) != 0 ||
                        (info.st_mode & S_IFMT) != S_IFDIR) {
                        return -1;
                    }
                }
            }
            buffer[index] = saved;
        }
    }
    return 0;
}

#define SHELL_STDIO_DEFAULT (-2)

static void shell_restore_redirects(int saved_input, int saved_output) {
    if (saved_output >= 0) {
        dup2(saved_output, STDOUT_FILENO);
        close(saved_output);
    } else if (saved_output == SHELL_STDIO_DEFAULT) {
        capax_stdio_reset(STDOUT_FILENO);
    }
    if (saved_input >= 0) {
        dup2(saved_input, STDIN_FILENO);
        close(saved_input);
    } else if (saved_input == SHELL_STDIO_DEFAULT) {
        capax_stdio_reset(STDIN_FILENO);
    }
}

static int shell_apply_redirects(const char *name, const char *redirect,
                                 const char *input, int *saved_input,
                                 int *saved_output) {
    *saved_input = -1;
    *saved_output = -1;
    if (input != 0) {
        if (capax_stdio_is_default(STDIN_FILENO)) {
            *saved_input = SHELL_STDIO_DEFAULT;
        } else {
            *saved_input = dup(STDIN_FILENO);
            if (*saved_input < 0) {
                command_error(name);
                return 0;
            }
        }
        int descriptor = open(input, O_RDONLY);
        if (descriptor < 0 || dup2(descriptor, STDIN_FILENO) < 0) {
            if (descriptor >= 0) {
                close(descriptor);
            }
            shell_restore_redirects(*saved_input, *saved_output);
            command_error(name);
            return 0;
        }
        close(descriptor);
    }
    if (redirect != 0) {
        if (capax_stdio_is_default(STDOUT_FILENO)) {
            *saved_output = SHELL_STDIO_DEFAULT;
        } else {
            *saved_output = dup(STDOUT_FILENO);
            if (*saved_output < 0) {
                shell_restore_redirects(*saved_input, *saved_output);
                command_error(name);
                return 0;
            }
        }
        int flags = O_WRONLY | O_CREAT |
                    (shell_redirect_append ? O_APPEND : O_TRUNC);
        int descriptor = open(redirect, flags);
        if (descriptor < 0 || dup2(descriptor, STDOUT_FILENO) < 0) {
            if (descriptor >= 0) {
                close(descriptor);
            }
            shell_restore_redirects(*saved_input, *saved_output);
            command_error(name);
            return 0;
        }
        close(descriptor);
    }
    return 1;
}

static int run_builtin(const char *name, char *arguments,
                       const char *redirect, const char *input) {
    if (strcmp(name, "eval") == 0) {
        char command[1024];
        char copy[512];
        size_t command_length = 0;
        size_t argument_length = strlen(arguments);
        if (argument_length >= sizeof(copy)) {
            command_error("eval");
            return 1;
        }
        memcpy(copy, arguments, argument_length + 1);
        char *cursor = copy;
        while (*cursor != 0) {
            cursor = shell_skip_separators(cursor);
            if (*cursor == 0) {
                break;
            }
            char *end = shell_find_separator(cursor);
            char saved = *end;
            *end = 0;
            char decoded[512];
            if (!shell_decode_word(cursor, decoded, sizeof(decoded))) {
                command_error("eval");
                return 1;
            }
            size_t length = strlen(decoded);
            if (command_length != 0) {
                if (command_length + 1 >= sizeof(command)) {
                    command_error("eval");
                    return 1;
                }
                command[command_length++] = ' ';
            }
            if (command_length + length + 1 >= sizeof(command)) {
                command_error("eval");
                return 1;
            }
            memcpy(command + command_length, decoded, length);
            command_length += length;
            command[command_length] = 0;
            if (saved == 0) {
                break;
            }
            cursor = end + 1;
        }
        int saved_input = -1;
        int saved_output = -1;
        if (!shell_apply_redirects("eval", redirect, input, &saved_input,
                                   &saved_output)) {
            return 1;
        }
        int status = 0;
        if (command_length != 0) {
            status = execute_text(command);
        }
        shell_restore_redirects(saved_input, saved_output);
        return status & 0xff;
    }
    if (strcmp(name, "set") == 0) {
        char copy[512];
        char values[MAX_POSITIONAL][MAX_POSITIONAL_LENGTH];
        size_t argument_length = strlen(arguments);
        if (argument_length >= sizeof(copy)) {
            command_error("set");
            return 1;
        }
        memcpy(copy, arguments, argument_length + 1);
        int count = 0;
        int first = 1;
        char *cursor = copy;
        while (*cursor != 0) {
            cursor = shell_skip_separators(cursor);
            if (*cursor == 0) {
                break;
            }
            char *end = shell_find_separator(cursor);
            char saved = *end;
            *end = 0;
            char decoded[512];
            if (!shell_decode_word(cursor, decoded, sizeof(decoded))) {
                command_error("set");
                return 1;
            }
            if (first) {
                first = 0;
                if (strcmp(decoded, "--") == 0) {
                    if (saved == 0) {
                        cursor = end;
                        break;
                    }
                    cursor = end + 1;
                    continue;
                }
                if (decoded[0] == '-' && decoded[1] != 0) {
                    command_error("set");
                    return 1;
                }
            }
            if (count >= MAX_POSITIONAL) {
                command_error("set");
                return 1;
            }
            size_t length = strlen(decoded);
            if (length >= MAX_POSITIONAL_LENGTH) {
                length = MAX_POSITIONAL_LENGTH - 1;
            }
            memcpy(values[count], decoded, length);
            values[count][length] = 0;
            count++;
            if (saved == 0) {
                break;
            }
            cursor = end + 1;
        }
        if (first) {
            return 0;
        }
        shell_positional_count = count;
        for (int index = 0; index < count; index++) {
            for (size_t byte = 0; byte < MAX_POSITIONAL_LENGTH; byte++) {
                shell_positional[index][byte] = values[index][byte];
            }
        }
        return 0;
    }
    if (strcmp(name, "read") == 0) {
        char variables[16][64];
        int variable_count = 0;
        char copy[512];
        size_t argument_length = strlen(arguments);
        if (argument_length >= sizeof(copy)) {
            command_error("read");
            return 1;
        }
        memcpy(copy, arguments, argument_length + 1);
        char *cursor = copy;
        int options = 1;
        while (*cursor != 0) {
            cursor = shell_skip_separators(cursor);
            if (*cursor == 0) {
                break;
            }
            char *end = shell_find_separator(cursor);
            char saved = *end;
            *end = 0;
            char decoded[64];
            if (!shell_decode_word(cursor, decoded, sizeof(decoded))) {
                command_error("read");
                return 1;
            }
            if (options && strcmp(decoded, "-r") == 0) {
                goto read_next_token;
            }
            if (options && decoded[0] == '-' && decoded[1] != 0) {
                command_error("read");
                return 1;
            }
            options = 0;
            if (!shell_name_start(decoded[0]) || decoded[0] == 0) {
                command_error("read");
                return 1;
            }
            for (size_t index = 0; decoded[index] != 0; index++) {
                if (!shell_name_character(decoded[index])) {
                    command_error("read");
                    return 1;
                }
            }
            if (variable_count >= 16) {
                command_error("read");
                return 1;
            }
            strcpy(variables[variable_count], decoded);
            variable_count++;
        read_next_token:
            if (saved == 0) {
                break;
            }
            cursor = end + 1;
        }
        if (variable_count == 0) {
            strcpy(variables[0], "REPLY");
            variable_count = 1;
        }
        int saved_input = -1;
        int saved_output = -1;
        if (!shell_apply_redirects("read", redirect, input, &saved_input,
                                   &saved_output)) {
            return 1;
        }
        char line[512];
        size_t length = 0;
        int saw_data = 0;
        int failed = 0;
        for (;;) {
            char byte = 0;
            ssize_t got = read(STDIN_FILENO, &byte, 1);
            if (got < 0) {
                failed = 1;
                break;
            }
            if (got == 0) {
                break;
            }
            saw_data = 1;
            if (byte == '\n') {
                break;
            }
            if (byte == '\r') {
                continue;
            }
            if (length + 1 < sizeof(line)) {
                line[length++] = byte;
            }
        }
        line[length] = 0;
        if (failed) {
            shell_restore_redirects(saved_input, saved_output);
            command_error("read");
            return 1;
        }
        if (!saw_data) {
            shell_restore_redirects(saved_input, saved_output);
            return 1;
        }
        while (length > 0 && (line[length - 1] == ' ' || line[length - 1] == '\t')) {
            line[--length] = 0;
        }
        char *field = line;
        while (*field == ' ' || *field == '\t') {
            field++;
        }
        for (int index = 0; index < variable_count; index++) {
            if (*field == 0) {
                if (setenv(variables[index], "", 1) != 0) {
                    shell_restore_redirects(saved_input, saved_output);
                    command_error("read");
                    return 1;
                }
                continue;
            }
            if (index == variable_count - 1) {
                if (setenv(variables[index], field, 1) != 0) {
                    shell_restore_redirects(saved_input, saved_output);
                    command_error("read");
                    return 1;
                }
                break;
            }
            char *start = field;
            while (*field != 0 && *field != ' ' && *field != '\t') {
                field++;
            }
            char *separator = field;
            while (*field == ' ' || *field == '\t') {
                field++;
            }
            *separator = 0;
            if (setenv(variables[index], start, 1) != 0) {
                shell_restore_redirects(saved_input, saved_output);
                command_error("read");
                return 1;
            }
        }
        shell_restore_redirects(saved_input, saved_output);
        return 0;
    }
    if (strcmp(name, "export") == 0) {
        char decoded[512];
        if (!shell_decode_word(arguments, decoded, sizeof(decoded))) {
            command_error("export");
            return 1;
        }
        const char *argument = shell_skip_separators(decoded);
        while (*argument == ' ') {
            argument++;
        }
        char variable[96];
        size_t variable_length = 0;
        while (argument[variable_length] != 0 && argument[variable_length] != '=' &&
               argument[variable_length] != ' ' &&
               variable_length < sizeof(variable) - 1) {
            variable[variable_length] = argument[variable_length];
            variable_length++;
        }
        if (variable_length == 0 || argument[variable_length] != '=') {
            command_error("export");
            return 1;
        }
        variable[variable_length] = 0;
        const char *value = argument + variable_length + 1;
        if (setenv(variable, value, 1) != 0) {
            command_error("export");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "unset") == 0) {
        char decoded[512];
        if (!shell_decode_word(arguments, decoded, sizeof(decoded))) {
            command_error("unset");
            return 1;
        }
        const char *argument = shell_skip_separators(decoded);
        while (*argument == ' ') {
            argument++;
        }
        char variable[96];
        size_t variable_length = 0;
        while (argument[variable_length] != 0 && argument[variable_length] != ' ' &&
               variable_length < sizeof(variable) - 1) {
            variable[variable_length] = argument[variable_length];
            variable_length++;
        }
        if (variable_length == 0) {
            command_error("unset");
            return 1;
        }
        variable[variable_length] = 0;
        if (unsetenv(variable) != 0) {
            command_error("unset");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "source") == 0 || strcmp(name, ".") == 0) {
        arguments = shell_skip_separators(arguments);
        shell_trim_trailing_separators(arguments);
        shell_decode_in_place(arguments);
        if (*arguments == 0) {
            command_error(name);
            return 1;
        }
        return shell_run_file(arguments, name);
    }
    if (strcmp(name, "cd") == 0) {
        arguments = shell_skip_separators(arguments);
        shell_trim_trailing_separators(arguments);
        shell_decode_in_place(arguments);
        if (arguments[0] == 0 || chdir(arguments) != 0) {
            command_error("cd");
            return 1;
        }
        print_text("cd ok\n");
        return 0;
    }
    if (strcmp(name, "save") == 0) {
        char path[128];
        char *path_start = shell_skip_separators(arguments);
        char *path_end = shell_find_separator(path_start);
        char *text = 0;
        if (*path_end != 0) {
            *path_end = 0;
            text = shell_skip_separators(path_end + 1);
        }
        if (*path_start == 0 || !shell_decode_word(path_start, path, sizeof(path))) {
            command_error("save");
            return 1;
        }
        if (text != 0) {
            shell_decode_in_place(text);
        }
        int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC);
        if (fd < 0) {
            command_error("save");
            return 1;
        }
        int failed = 0;
        const char *write_text = text == 0 ? "" : text;
        if (write(fd, write_text, strlen(write_text)) < 0 || write(fd, "\n", 1) < 0) {
            failed = 1;
        }
        if (close(fd) != 0) {
            failed = 1;
        }
        if (failed != 0) {
            command_error("save");
            return 1;
        }
        print_text("saved\n");
        return 0;
    }
    if (strcmp(name, "mkdir") == 0) {
        arguments = shell_skip_separators(arguments);
        shell_trim_trailing_separators(arguments);
        shell_decode_in_place(arguments);
        if (strncmp(arguments, "-p", 2) == 0 &&
            (arguments[2] == ' ' || arguments[2] == '\t')) {
            char *path = shell_skip_separators(arguments + 2);
            if (path[0] == 0 || shell_make_directories(path) != 0) {
                command_error("mkdir");
                return 1;
            }
            return 0;
        }
        if (arguments[0] == 0 || mkdir(arguments, 0755) != 0) {
            command_error("mkdir");
            return 1;
        }
        print_text("mkdir ok\n");
        return 0;
    }
    if (strcmp(name, "run") == 0) {
        char *image = shell_skip_separators(arguments);
        if (*image == 0) {
            command_error("run");
            return 1;
        }
        char *rest = shell_find_separator(image);
        if (*rest != 0) {
            *rest = 0;
            rest = shell_skip_separators(rest + 1);
        }
        shell_decode_in_place(image);
        if (*image == 0) {
            command_error("run");
            return 1;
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
        long status = (redirect == 0 && input == 0)
                           ? spawn_with_argv(image, argv_stream, argv_length)
                           : spawn_redirected(image, argv_stream, argv_length,
                                              redirect, input);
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
        errno = 0x55;
        tls_probe = 11;
        tls_bss_probe = 44;
        pthread_t thread;
        void *result = 0;
        if (pthread_create(&thread, 0, thread_worker, (void *)0x5678) != 0 ||
            pthread_join(thread, &result) != 0) {
            command_error("threadtest");
            return 1;
        }
        if (errno != 0x55 || tls_probe != 11 || tls_bss_probe != 44) {
            command_error("threadtest");
            return 1;
        }
        if (thread_value != 0x5678 || result != (void *)0x1234) {
            command_error("threadtest");
            return 1;
        }
        thread_counter = 0;
        pthread_t first;
        pthread_t second;
        void *mutex_result = 0;
        if (pthread_create(&first, 0, thread_mutex_worker, 0) != 0 ||
            pthread_create(&second, 0, thread_mutex_worker, 0) != 0 ||
            pthread_join(first, &mutex_result) != 0 ||
            mutex_result != (void *)0x4321 ||
            pthread_join(second, &mutex_result) != 0 ||
            mutex_result != (void *)0x4321 ||
            thread_counter != 20) {
            command_error("threadtest");
            return 1;
        }
        thread_cond_ready = 0;
        thread_cond_seen = 0;
        pthread_t waiter;
        if (pthread_create(&waiter, 0, thread_cond_worker, 0) != 0) {
            command_error("threadtest");
            return 1;
        }
        pthread_mutex_lock(&thread_mutex);
        while (!thread_cond_ready) {
            pthread_mutex_unlock(&thread_mutex);
            usleep(1000);
            pthread_mutex_lock(&thread_mutex);
        }
        thread_cond_seen = 1;
        pthread_cond_signal(&thread_cond);
        pthread_mutex_unlock(&thread_mutex);
        if (pthread_join(waiter, &mutex_result) != 0 ||
            mutex_result != (void *)0x8765) {
            command_error("threadtest");
            return 1;
        }
        print_text("capax-thread: ok\n");
        return 0;
    }
    if (strcmp(name, "pthreadtest") == 0) {
        pthread_t self = pthread_self();
        if (pthread_equal(self, 0) || !pthread_equal(self, self) ||
            !pthread_equal(self, pthread_self())) {
            command_error("pthreadtest");
            return 1;
        }
        pthread_key_t key;
        if (pthread_key_create(&key, pthread_value_destructor) != 0 ||
            pthread_setspecific(key, (void *)0x1234) != 0 ||
            pthread_getspecific(key) != (void *)0x1234) {
            command_error("pthreadtest");
            return 1;
        }
        pthread_test_key = key;
        pthread_key_worker_ok = 0;
        pthread_key_destructed = 0;
        pthread_t worker;
        void *worker_result = 0;
        if (pthread_create(&worker, 0, pthread_value_worker, 0) != 0 ||
            pthread_join(worker, &worker_result) != 0 ||
            worker_result != (void *)0x1111 || !pthread_key_worker_ok ||
            !pthread_key_destructed) {
            command_error("pthreadtest");
            return 1;
        }
        if (pthread_getspecific(key) != (void *)0x1234 ||
            pthread_key_delete(key) != 0) {
            command_error("pthreadtest");
            return 1;
        }
        pthread_cond_t timeout_condition = PTHREAD_COND_INITIALIZER;
        pthread_mutex_t timeout_mutex = PTHREAD_MUTEX_INITIALIZER;
        struct timespec deadline;
        if (pthread_mutex_lock(&timeout_mutex) != 0 ||
            clock_gettime(CLOCK_REALTIME, &deadline) != 0) {
            command_error("pthreadtest");
            return 1;
        }
        deadline.tv_nsec += 20000000L;
        if (deadline.tv_nsec >= 1000000000L) {
            deadline.tv_sec++;
            deadline.tv_nsec -= 1000000000L;
        }
        int timeout_result = pthread_cond_timedwait(&timeout_condition, &timeout_mutex, &deadline);
        if (pthread_mutex_unlock(&timeout_mutex) != 0 || timeout_result != ETIMEDOUT) {
            command_error("pthreadtest");
            return 1;
        }
        pthread_detach_done = 0;
        pthread_t detached;
        if (pthread_create(&detached, 0, pthread_detach_worker, 0) != 0 ||
            pthread_detach(detached) != 0 || pthread_join(detached, 0) == 0) {
            command_error("pthreadtest");
            return 1;
        }
        while (!pthread_detach_done) {
            usleep(1000);
        }
        print_text("capax-pthread: ok\n");
        return 0;
    }
    if (strcmp(name, "polltest") == 0) {
        int fds[2];
        if (pipe(fds) != 0) {
            command_error("polltest");
            return 1;
        }
        struct pollfd pending;
        pending.fd = fds[0];
        pending.events = POLLIN;
        pending.revents = 0;
        if (poll(&pending, 1, 0) != 0 || write(fds[1], "p", 1) != 1 ||
            poll(&pending, 1, 0) != 1 || (pending.revents & POLLIN) == 0) {
            command_error("polltest");
            return 1;
        }
        char byte = 0;
        if (read(fds[0], &byte, 1) != 1 || byte != 'p') {
            command_error("polltest");
            return 1;
        }
        fd_set readable;
        struct timeval timeout;
        FD_ZERO(&readable);
        FD_SET(fds[0], &readable);
        timeout.tv_sec = 0;
        timeout.tv_usec = 0;
        if (select(fds[0] + 1, &readable, 0, 0, &timeout) != 0) {
            command_error("polltest");
            return 1;
        }
        if (close(fds[1]) != 0 || poll(&pending, 1, 0) != 1 ||
            (pending.revents & POLLIN) == 0) {
            command_error("polltest");
            return 1;
        }
        if (close(fds[0]) != 0) {
            command_error("polltest");
            return 1;
        }
        int file_fd = open("/polltest.out", O_WRONLY | O_CREAT | O_TRUNC);
        struct pollfd file_poll;
        file_poll.fd = file_fd;
        file_poll.events = POLLIN | POLLOUT;
        file_poll.revents = 0;
        if (file_fd < 0 || write(file_fd, "hi", 2) != 2 ||
            poll(&file_poll, 1, 0) != 1 ||
            (file_poll.revents & POLLOUT) == 0) {
            command_error("polltest");
            return 1;
        }
        struct stat file_info;
        struct stat path_info;
        if (fstat(file_fd, &file_info) != 0 ||
            stat("/polltest.out", &path_info) != 0 ||
            (file_info.st_mode & S_IFMT) != S_IFREG ||
            file_info.st_size != 2 || path_info.st_size != 2 ||
            close(file_fd) != 0 || unlink("/polltest.out") != 0) {
            command_error("polltest");
            return 1;
        }
        int null_fd = open("/dev/null", O_RDWR);
        struct pollfd null_poll;
        null_poll.fd = null_fd;
        null_poll.events = POLLIN | POLLOUT;
        null_poll.revents = 0;
        if (null_fd < 0 || poll(&null_poll, 1, 0) != 1 ||
            (null_poll.revents & (POLLIN | POLLOUT)) != (POLLIN | POLLOUT) ||
            close(null_fd) != 0) {
            command_error("polltest");
            return 1;
        }
        print_text("capax-poll: ok\n");
        return 0;
    }
    if (strcmp(name, "nonblocktest") == 0) {
        int tcp = socket(AF_INET, SOCK_STREAM, 0);
        int udp = socket(AF_INET, SOCK_DGRAM, 0);
        if (tcp < 3 || udp < 3 || fcntl(tcp, F_GETFL) != 0 ||
            fcntl(tcp, F_SETFL, O_NONBLOCK) != 0 ||
            fcntl(tcp, F_GETFL) != O_NONBLOCK ||
            fcntl(udp, F_SETFL, O_NONBLOCK) != 0) {
            command_error("nonblocktest");
            return 1;
        }
        struct sockaddr_in address;
        for (unsigned int i = 0; i < sizeof(address); i++) {
            ((unsigned char *)&address)[i] = 0;
        }
        address.sin_family = AF_INET;
        address.sin_port = htons(19003);
        address.sin_addr.s_addr = 0;
        if (bind(tcp, (struct sockaddr *)&address, sizeof(address)) != 0 ||
            listen(tcp, 1) != 0) {
            command_error("nonblocktest");
            return 1;
        }
        errno = 0;
        if (accept(tcp, 0, 0) != -1 || errno != EAGAIN) {
            command_error("nonblocktest");
            return 1;
        }
        struct sockaddr_in udp_address;
        for (unsigned int i = 0; i < sizeof(udp_address); i++) {
            ((unsigned char *)&udp_address)[i] = 0;
        }
        udp_address.sin_family = AF_INET;
        udp_address.sin_port = htons(19004);
        udp_address.sin_addr.s_addr = 0;
        if (bind(udp, (struct sockaddr *)&udp_address, sizeof(udp_address)) != 0) {
            command_error("nonblocktest");
            return 1;
        }
        errno = 0;
        char byte = 0;
        if (recv(udp, &byte, 1, 0) != -1 || errno != EAGAIN) {
            command_error("nonblocktest");
            return 1;
        }
        close(tcp);
        close(udp);
        print_text("capax-nonblock: ok\n");
        return 0;
    }
    if (strcmp(name, "errortest") == 0) {
        if (strcmp(strerror(ENOENT), "No such file or directory") != 0) {
            command_error("errortest");
            return 1;
        }
        errno = 0;
        if (open("/definitely-missing", O_RDONLY) != -1 || errno != ENOENT ||
            close(999) != -1 || errno != EBADF) {
            command_error("errortest");
            return 1;
        }
        errno = 0;
        if (malloc((size_t)-1) != 0 || errno != ENOMEM ||
            socket(123, SOCK_STREAM, 0) != -1 || errno != EINVAL) {
            command_error("errortest");
            return 1;
        }
        int fds[2];
        if (pipe(fds) != 0) {
            command_error("errortest");
            return 1;
        }
        errno = 0;
        if (lseek(fds[0], 0, SEEK_SET) != -1 || errno != ESPIPE) {
            command_error("errortest");
            return 1;
        }
        close(fds[0]);
        close(fds[1]);
        print_text("capax-errno: ok\n");
        return 0;
    }
    if (strcmp(name, "brktest") == 0) {
        void *initial = sbrk(0);
        if (initial == (void *)-1) {
            command_error("brktest");
            return 1;
        }
        void *first = sbrk(4096);
        if (first != initial || first == (void *)-1) {
            command_error("brktest");
            return 1;
        }
        unsigned char *bytes = (unsigned char *)first;
        bytes[0] = 0x5a;
        bytes[4095] = 0xa5;
        if (sbrk(0) != (void *)(bytes + 4096) ||
            brk(first) != 0 || sbrk(0) != initial ||
            bytes[0] != 0x5a || bytes[4095] != 0xa5) {
            command_error("brktest");
            return 1;
        }
        print_text("capax-brk: ok\n");
        return 0;
    }
    if (strcmp(name, "mmaptest") == 0) {
        unsigned char *first = (unsigned char *)mmap(
            0, 8192, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (first == MAP_FAILED || ((unsigned long)first & 4095UL) != 0 ||
            first[0] != 0 || first[8191] != 0) {
            command_error("mmaptest");
            return 1;
        }
        first[0] = 0x5a;
        first[8191] = 0xa5;
        unsigned char *second = (unsigned char *)mmap(
            0, 4096, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (second == MAP_FAILED || second == first || second[0] != 0 ||
            first[0] != 0x5a || first[8191] != 0xa5 ||
            mprotect(second, 4096, PROT_READ) != 0) {
            command_error("mmaptest");
            return 1;
        }
        pid_t child = fork();
        if (child == 0) {
            if (first[0] != 0x5a || first[8191] != 0xa5 || second[0] != 0) {
                _exit(2);
            }
            unsigned char *third = (unsigned char *)mmap(
                0, 4096, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (third == MAP_FAILED || third == first || third == second) {
                _exit(3);
            }
            _exit(0);
        }
        int status = 0;
        if (child < 0 || waitpid(child, &status, 0) != child ||
            !WIFEXITED(status) || WEXITSTATUS(status) != 0 ||
            mprotect(second, 4096, PROT_READ | PROT_WRITE) != 0 ||
            munmap(first, 8192) != 0) {
            command_error("mmaptest");
            return 1;
        }
        second[0] = 0x33;
        if (second[0] != 0x33) {
            command_error("mmaptest");
            return 1;
        }
        unsigned char *reused = (unsigned char *)mmap(
            0, 8192, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (reused == MAP_FAILED || reused != first || reused[0] != 0 ||
            reused[8191] != 0 || munmap(reused, 8192) != 0) {
            command_error("mmaptest");
            return 1;
        }
        print_text("capax-mmap: ok\n");
        return 0;
    }
    if (strcmp(name, "stringtest") == 0) {
        char buffer[32];
        strcpy(buffer, "hello");
        if (strcmp(buffer, "hello") != 0 || strlen(buffer) != 5 ||
            strcat(buffer, " world") != buffer ||
            strcmp(buffer, "hello world") != 0 ||
            strncat(buffer, "!!", 1) != buffer ||
            strcmp(buffer, "hello world!") != 0) {
            command_error("stringtest");
            return 1;
        }
        char *found = strchr(buffer, 'w');
        char *last = strrchr(buffer, 'o');
        if (found == 0 || strcmp(found, "world!") != 0 ||
            last == 0 || strcmp(last, "orld!") != 0 ||
            strstr(buffer, "lo wo") != buffer + 3 ||
            strstr(buffer, "missing") != 0) {
            command_error("stringtest");
            return 1;
        }
        char copied[8];
        for (unsigned int i = 0; i < sizeof(copied); i++) {
            copied[i] = 'x';
        }
        strncpy(copied, "ab", sizeof(copied));
        if (copied[0] != 'a' || copied[1] != 'b' || copied[2] != 0 ||
            copied[7] != 0) {
            command_error("stringtest");
            return 1;
        }
        char overlap[8];
        strcpy(overlap, "abcdef");
        memmove(overlap + 1, overlap, 5);
        if (strcmp(overlap, "aabcde") != 0 ||
            memcmp("abc", "abd", 3) >= 0 || memcmp("abc", "abc", 3) != 0 ||
            memchr("abc", 'b', 3) == 0) {
            command_error("stringtest");
            return 1;
        }
        char *duplicate = strdup("duplicate");
        if (duplicate == 0 || strcmp(duplicate, "duplicate") != 0) {
            command_error("stringtest");
            return 1;
        }
        free(duplicate);
        print_text("capax-string: ok\n");
        return 0;
    }
    if (strcmp(name, "stdio2test") == 0) {
        FILE *file = fopen("/stdio2.out", "w+");
        if (file == 0 || fputs("alpha\nbeta\n", file) < 0 ||
            fseek(file, 0, SEEK_SET) != 0) {
            command_error("stdio2test");
            return 1;
        }
        char line[16];
        if (fgets(line, sizeof(line), file) == 0 ||
            strcmp(line, "alpha\n") != 0 || ftell(file) != 6 ||
            fseek(file, 0, SEEK_END) != 0 || ftell(file) != 11 ||
            fseek(file, 0, SEEK_SET) != 0 || fgetc(file) != 'a' ||
            ungetc('a', file) != 'a' || fgetc(file) != 'a') {
            command_error("stdio2test");
            return 1;
        }
        fseek(file, 0, SEEK_END);
        if (fgetc(file) != EOF || !feof(file) || ferror(file)) {
            command_error("stdio2test");
            return 1;
        }
        char *dynamic_line = 0;
        size_t dynamic_size = 0;
        rewind(file);
        if (getline(&dynamic_line, &dynamic_size, file) < 0 ||
            dynamic_line == 0 || strcmp(dynamic_line, "alpha\n") != 0) {
            if (dynamic_line != 0) {
                free(dynamic_line);
            }
            command_error("stdio2test");
            return 1;
        }
        free(dynamic_line);
        if (fclose(file) != 0 || unlink("/stdio2.out") != 0) {
            command_error("stdio2test");
            return 1;
        }
        print_text("capax-stdio2: ok\n");
        return 0;
    }
    if (strcmp(name, "stdiotest") == 0) {
        printf("capax-stdio: %d %s %x\n", 42, "ok", 42);
        FILE *file = fopen("/stdio.out", "w");
        if (file == 0 || fprintf(file, "%d", 123) != 3 || fclose(file) != 0) {
            command_error("stdiotest");
            return 1;
        }
        file = fopen("/stdio.out", "r");
        char buffer[16];
        for (unsigned int i = 0; i < sizeof(buffer); i++) {
            buffer[i] = 0;
        }
        if (file == 0 || fread(buffer, 1, 15, file) != 3 ||
            strncmp(buffer, "123", 3) != 0 || fclose(file) != 0 ||
            unlink("/stdio.out") != 0) {
            command_error("stdiotest");
            return 1;
        }
        print_text("capax-stdio: ok\n");
        return 0;
    }
    if (strcmp(name, "duptest") == 0) {
        int fd = open("/dup.out", O_WRONLY | O_CREAT | O_TRUNC);
        if (fd < 0) {
            command_error("duptest");
            return 1;
        }
        int duplicate = dup(fd);
        if (duplicate < 0 || dup2(fd, 18) != 18 ||
            write(fd, "ab", 2) != 2 || write(duplicate, "cd", 2) != 2 ||
            write(18, "ef", 2) != 2) {
            command_error("duptest");
            return 1;
        }
        struct stat info;
        if (fstat(fd, &info) != 0 || info.st_size != 6 ||
            close(fd) != 0 || close(duplicate) != 0 || close(18) != 0 ||
            unlink("/dup.out") != 0) {
            command_error("duptest");
            return 1;
        }
        print_text("capax-dup: ok\n");
        return 0;
    }
    if (strcmp(name, "malloctest") == 0) {
        unsigned char *first = (unsigned char *)malloc(128);
        unsigned char *second = (unsigned char *)malloc(256);
        if (first == 0 || second == 0) {
            command_error("malloctest");
            return 1;
        }
        first[0] = 'a';
        second[0] = 'b';
        free(first);
        unsigned char *third = (unsigned char *)malloc(64);
        unsigned char *zeroed = (unsigned char *)calloc(8, 8);
        if (third == 0 || zeroed == 0 || zeroed[63] != 0) {
            command_error("malloctest");
            return 1;
        }
        third[0] = 'c';
        unsigned char *grown = (unsigned char *)malloc(16);
        if (grown == 0) {
            command_error("malloctest");
            return 1;
        }
        grown[0] = 'z';
        grown = (unsigned char *)realloc(grown, 1024);
        if (grown == 0 || grown[0] != 'z') {
            command_error("malloctest");
            return 1;
        }
        free(second);
        free(third);
        free(zeroed);
        free(grown);
        unsigned char *large = (unsigned char *)malloc(40000);
        if (large == 0) {
            command_error("malloctest");
            return 1;
        }
        large[0] = 0x11;
        large[39999] = 0x22;
        large = (unsigned char *)realloc(large, 50000);
        if (large == 0 || large[0] != 0x11 || large[39999] != 0x22) {
            command_error("malloctest");
            return 1;
        }
        free(large);
        print_text("capax-malloc: ok\n");
        return 0;
    }
    if (strcmp(name, "seektest") == 0) {
        int fd = open("/seek.out", O_RDWR | O_CREAT | O_TRUNC);
        if (fd < 0 || write(fd, "abcdef", 6) != 6 ||
            lseek(fd, 2, SEEK_SET) != 2) {
            command_error("seektest");
            return 1;
        }
        char buffer[8];
        if (read(fd, buffer, 4) != 4 || strncmp(buffer, "cdef", 4) != 0 ||
            lseek(fd, -2, SEEK_END) != 4 ||
            read(fd, buffer, 2) != 2 || strncmp(buffer, "ef", 2) != 0 ||
            lseek(fd, 0, SEEK_CUR) != 6) {
            command_error("seektest");
            return 1;
        }
        close(fd);
        if (unlink("/seek.out") != 0) {
            command_error("seektest");
            return 1;
        }
        print_text("capax-seek: ok\n");
        return 0;
    }
    if (strcmp(name, "sigchldtest") == 0) {
        sigchld_seen = 0;
        if (signal(SIGCHLD, sigchld_handler) == SIG_ERR) {
            command_error("sigchldtest");
            return 1;
        }
        pid_t child = fork();
        if (child == 0) {
            _exit(7);
        }
        if (child < 0) {
            command_error("sigchldtest");
            return 1;
        }
        for (int i = 0; i < 100 && sigchld_seen == 0; i++) {
            usleep(1000);
        }
        int status = 0;
        pid_t waited = waitpid(child, &status, 0);
        (void)signal(SIGCHLD, SIG_DFL);
        if (sigchld_seen != 0 && waited == child && WIFEXITED(status) &&
            WEXITSTATUS(status) == 7) {
            print_text("capax-sigchld: ok\n");
            return 0;
        }
        command_error("sigchldtest");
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
    if (strcmp(name, "consoleinputtest") == 0) {
        int fd = open("/dev/console", O_RDONLY);
        if (fd < 0) {
            command_error("consoleinputtest");
            return 1;
        }
        char byte = 0;
        if (read(fd, &byte, 1) != 1) {
            close(fd);
            command_error("consoleinputtest");
            return 1;
        }
        close(fd);
        const char prefix[] = "capax-console-input: ";
        write(1, prefix, sizeof(prefix) - 1);
        write(1, &byte, 1);
        write(1, "\n", 1);
        return 0;
    }
    if (strcmp(name, "consoletest") == 0) {
        int fd = open("/dev/console", O_WRONLY);
        if (fd < 0) {
            command_error("consoletest");
            return 1;
        }
        const char message[] = "capax-console: ok\n";
        if (write(fd, message, sizeof(message) - 1) != (ssize_t)(sizeof(message) - 1) ||
            close(fd) != 0) {
            command_error("consoletest");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "devtest") == 0) {
        char buffer[4];
        char block_buffer[8];
        struct stat dev_info;
        struct stat console_info;
        struct stat block_info;
        if (stat("/dev", &dev_info) != 0 ||
            (dev_info.st_mode & S_IFMT) != S_IFDIR ||
            stat("/dev/console", &console_info) != 0 ||
            (console_info.st_mode & S_IFMT) != S_IFCHR) {
            command_error("devtest");
            return 1;
        }
        int file_fd = open("/polltest.out", O_WRONLY | O_CREAT | O_TRUNC);
        struct pollfd file_poll;
        file_poll.fd = file_fd;
        file_poll.events = POLLIN | POLLOUT;
        file_poll.revents = 0;
        if (file_fd < 0 || write(file_fd, "hi", 2) != 2 ||
            poll(&file_poll, 1, 0) != 1 ||
            (file_poll.revents & POLLOUT) == 0) {
            command_error("polltest");
            return 1;
        }
        struct stat file_info;
        struct stat path_info;
        if (fstat(file_fd, &file_info) != 0 ||
            stat("/polltest.out", &path_info) != 0 ||
            (file_info.st_mode & S_IFMT) != S_IFREG ||
            file_info.st_size != 2 || path_info.st_size != 2 ||
            close(file_fd) != 0 || unlink("/polltest.out") != 0) {
            command_error("polltest");
            return 1;
        }
        int null_fd = open("/dev/null", O_RDWR);
        if (null_fd < 0 || write(null_fd, "abc", 3) != 3 ||
            read(null_fd, buffer, 4) != 0 || close(null_fd) != 0) {
            command_error("devtest");
            return 1;
        }
        int zero_fd = open("/dev/zero", O_RDONLY);
        if (zero_fd < 0 || read(zero_fd, buffer, 4) != 4 ||
            buffer[0] != 0 || buffer[1] != 0 || buffer[2] != 0 ||
            buffer[3] != 0 || close(zero_fd) != 0) {
            command_error("devtest");
            return 1;
        }
        if (stat("/dev/block0", &block_info) != 0 ||
            (block_info.st_mode & S_IFMT) != S_IFBLK) {
            command_error("devtest");
            return 1;
        }
        int block_fd = open("/dev/block0", O_RDONLY);
        if (block_fd < 0 || read(block_fd, block_buffer, 8) != 8 ||
            lseek(block_fd, 0, SEEK_SET) != 0 ||
            read(block_fd, block_buffer, 8) != 8 || close(block_fd) != 0) {
            command_error("devtest");
            return 1;
        }
        int block_write = open("/dev/block0", O_RDWR);
        if (block_write >= 0) {
            close(block_write);
            command_error("devtest");
            return 1;
        }
        print_text("capax-dev: ok\n");
        return 0;
    }
    if (strcmp(name, "tcpserver") == 0) {
        int listening = socket(AF_INET, SOCK_STREAM, 0);
        if (listening < 0) {
            command_error("tcpserver");
            return 1;
        }
        struct sockaddr_in local;
        for (unsigned int i = 0; i < sizeof(local); i++) {
            ((unsigned char *)&local)[i] = 0;
        }
        local.sin_family = AF_INET;
        local.sin_port = htons(19002);
        local.sin_addr.s_addr = htonl(INADDR_ANY);
        if (bind(listening, (const struct sockaddr *)&local, sizeof(local)) != 0 ||
            listen(listening, 4) != 0) {
            close(listening);
            command_error("tcpserver");
            return 1;
        }
        struct pollfd idle;
        idle.fd = listening;
        idle.events = POLLIN;
        idle.revents = 0;
        if (poll(&idle, 1, 0) != 0) {
            close(listening);
            command_error("tcpserver");
            return 1;
        }
        fd_set idle_select;
        struct timeval idle_timeout;
        FD_ZERO(&idle_select);
        FD_SET(listening, &idle_select);
        idle_timeout.tv_sec = 0;
        idle_timeout.tv_usec = 0;
        if (select(listening + 1, &idle_select, 0, 0, &idle_timeout) != 0) {
            close(listening);
            command_error("tcpserver");
            return 1;
        }
        print_text("capax-tcpserver: listening\n");
        for (int connection_index = 0; connection_index < 2; connection_index++) {
            if (connection_index == 0) {
                fd_set readable;
                struct timeval timeout;
                FD_ZERO(&readable);
                FD_SET(listening, &readable);
                timeout.tv_sec = 5;
                timeout.tv_usec = 0;
                if (select(listening + 1, &readable, 0, 0, &timeout) != 1 ||
                    !FD_ISSET(listening, &readable)) {
                    close(listening);
                    command_error("tcpserver");
                    return 1;
                }
            } else {
                struct pollfd pending;
                pending.fd = listening;
                pending.events = POLLIN;
                pending.revents = 0;
                if (poll(&pending, 1, 5000) != 1 ||
                    (pending.revents & POLLIN) == 0) {
                    close(listening);
                    command_error("tcpserver");
                    return 1;
                }
            }
            struct sockaddr_in peer;
            socklen_t peer_length = sizeof(peer);
            int connection = accept(listening, (struct sockaddr *)&peer, &peer_length);
            if (connection < 0) {
                close(listening);
                command_error("tcpserver");
                return 1;
            }
            if (peer.sin_family != AF_INET || peer.sin_port == 0) {
                close(connection);
                close(listening);
                command_error("tcpserver");
                return 1;
            }
            struct sockaddr_in local_name;
            struct sockaddr_in peer_name;
            socklen_t local_length = sizeof(local_name);
            socklen_t name_length = sizeof(peer_name);
            if (getsockname(connection, (struct sockaddr *)&local_name,
                            &local_length) != 0 ||
                ntohs(local_name.sin_port) != 19002 ||
                getpeername(connection, (struct sockaddr *)&peer_name,
                            &name_length) != 0 ||
                peer_name.sin_port == 0) {
                close(connection);
                close(listening);
                command_error("tcpserver");
                return 1;
            }
            if (connection_index == 0) {
                print_text("capax-tcpserver: peer\n");
            }
            char request[32];
            ssize_t received = recv(connection, request, sizeof(request), 0);
            if (received > 0) {
                send(connection, request, (size_t)received, 0);
            }
            close(connection);
            if (received <= 0) {
                close(listening);
                command_error("tcpserver");
                return 1;
            }
            if (connection_index == 0) {
                print_text("capax-tcpserver: second\n");
            }
        }
        close(listening);
        print_text("capax-tcpserver: ok\n");
        return 0;
    }
    if (strcmp(name, "envstress") == 0) {
        char value[121];
        for (int index = 0; index < 120; index++) {
            value[index] = 'x';
        }
        value[120] = 0;
        for (int index = 0; index < 200; index++) {
            if (setenv("CAPAX_ENV_STRESS", value, 1) != 0 ||
                getenv("CAPAX_ENV_STRESS") == 0 ||
                strcmp(getenv("CAPAX_ENV_STRESS"), value) != 0) {
                command_error("envstress");
                return 1;
            }
        }
        if (unsetenv("CAPAX_ENV_STRESS") != 0 || getenv("CAPAX_ENV_STRESS") != 0) {
            command_error("envstress");
            return 1;
        }
        print_text("capax-env: ok\n");
        return 0;
    }
    if (strcmp(name, "putenvtest") == 0) {
        static char entry[] = "CAPAX_PUTENV=ok";
        if (putenv(entry) != 0 || getenv("CAPAX_PUTENV") == 0 ||
            strcmp(getenv("CAPAX_PUTENV"), "ok") != 0 ||
            setenv("CAPAX_CLEAR", "x", 1) != 0 || clearenv() != 0 ||
            getenv("CAPAX_PUTENV") != 0 || getenv("CAPAX_CLEAR") != 0) {
            command_error("putenvtest");
            return 1;
        }
        print_text("capax-putenv: ok\n");
        return 0;
    }
    if (strcmp(name, "return") == 0) {
        if (shell_function_depth <= 0) {
            command_error("return");
            return 1;
        }
        int status = shell_last_status & 0xff;
        char decoded[64];
        if (!shell_decode_word(arguments, decoded, sizeof(decoded))) {
            command_error("return");
            return 1;
        }
        const char *argument = shell_skip_separators(decoded);
        if (*argument != 0) {
            int value = 0;
            int digits = 0;
            while (*argument >= '0' && *argument <= '9') {
                value = value * 10 + (*argument - '0');
                argument++;
                digits++;
            }
            while (*argument == ' ' || *argument == '\t') {
                argument++;
            }
            if (digits == 0 || *argument != 0) {
                command_error("return");
                return 1;
            }
            status = value & 0xff;
        }
        shell_return_status = status;
        shell_return_requested = 1;
        return status;
    }
    if (strcmp(name, "shift") == 0) {
        if (shell_positional_count <= 0) {
            command_error("shift");
            return 1;
        }
        for (int index = 0; index + 1 < shell_positional_count; index++) {
            for (size_t byte = 0; byte < MAX_POSITIONAL_LENGTH; byte++) {
                shell_positional[index][byte] = shell_positional[index + 1][byte];
            }
        }
        shell_positional_count--;
        return 0;
    }
    if (strcmp(name, "break") == 0) {
        if (shell_loop_depth <= 0) {
            command_error("break");
            return 1;
        }
        shell_break_requested = 1;
        return 0;
    }
    if (strcmp(name, "continue") == 0) {
        if (shell_loop_depth <= 0) {
            command_error("continue");
            return 1;
        }
        shell_continue_requested = 1;
        return 0;
    }
    if (strcmp(name, "exit") == 0) {
        return 0;
    }
    return -1;
}

static int shell_exit(const char *name) {
    return strcmp(name, "exit") == 0;
}

static int expand_environment(const char *input, char *output, size_t capacity) {
    size_t input_position = 0;
    size_t output_length = 0;
    int quote = 0;
    int at_word_start = 1;
    while (input[input_position] != 0) {
        char character = input[input_position];
        if (quote == 0) {
            if (character == '#' && at_word_start) {
                break;
            }
            if (character == '\'') {
                quote = 1;
                at_word_start = 0;
                input_position++;
                continue;
            }
            if (character == '"') {
                quote = 2;
                at_word_start = 0;
                input_position++;
                continue;
            }
            if (character == '\\') {
                at_word_start = 0;
                input_position++;
                if (input[input_position] == 0) {
                    return 0;
                }
                if (!shell_append_protected(output, &output_length, capacity,
                                            (unsigned char)input[input_position], 1)) {
                    return 0;
                }
                input_position++;
                continue;
            }
            if (character == '$') {
                at_word_start = 0;
                if (!shell_expand_variable(input, &input_position, output,
                                           &output_length, capacity, 0)) {
                    return 0;
                }
                continue;
            }
            if (character == SHELL_ESCAPE || character == SHELL_EMPTY) {
                at_word_start = 0;
                if (!shell_append_protected(output, &output_length, capacity,
                                            (unsigned char)character, 1)) {
                    return 0;
                }
                input_position++;
                continue;
            }
            if (character == ' ' || character == '\t' || character == '|' ||
                character == '>' || character == '<' || character == ';' ||
                character == '&') {
                at_word_start = 1;
            } else {
                at_word_start = 0;
            }
            if (!shell_append_byte(output, &output_length, capacity,
                                   (unsigned char)character)) {
                return 0;
            }
            input_position++;
            continue;
        }
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
                at_word_start = 0;
                if (!shell_append_byte(output, &output_length, capacity, SHELL_EMPTY)) {
                    return 0;
                }
                input_position++;
                continue;
            }
            if (!shell_append_protected(output, &output_length, capacity,
                                        (unsigned char)character, 1)) {
                return 0;
            }
            input_position++;
            continue;
        }
        if (character == '"') {
            quote = 0;
            at_word_start = 0;
            if (!shell_append_byte(output, &output_length, capacity, SHELL_EMPTY)) {
                return 0;
            }
            input_position++;
            continue;
        }
        if (character == '\\') {
            char next = input[input_position + 1];
            if (next == '"' || next == '\\' || next == '$') {
                if (!shell_append_protected(output, &output_length, capacity,
                                            (unsigned char)next, 1)) {
                    return 0;
                }
                input_position += 2;
                continue;
            }
            if (!shell_append_protected(output, &output_length, capacity,
                                        (unsigned char)character, 1)) {
                return 0;
            }
            input_position++;
            continue;
        }
        if (character == '$') {
            if (!shell_expand_variable(input, &input_position, output,
                                       &output_length, capacity, 1)) {
                return 0;
            }
            continue;
        }
        if (!shell_append_protected(output, &output_length, capacity,
                                    (unsigned char)character, 1)) {
            return 0;
        }
        input_position++;
    }
    if (quote != 0) {
        return 0;
    }
    if (output_length >= capacity) {
        return 0;
    }
    output[output_length] = 0;
    return 1;
}

static const char shell_help[] =
    "capax-sh builtins: help cd source . export unset run save mkdir shmemtest forktest exectest upcalltest signaltest killtest redirtest pipetest threadtest polltest sigpipetest execsigtest consoletest consoleinputtest devtest tcpserver sigchldtest duptest seektest malloctest stdiotest stdio2test stringtest mmaptest brktest errortest nonblocktest putenvtest envstress pthreadtest eval set read return shift break continue exit; utilities: echo printf tr pwd ls cat wc head tail grep cp touch mkdir rmdir rm mv seq sleep basename dirname env printenv test [ sort uname echoargs true false; redirection: run <image> > <path>, <utility> >> <path>, cat < <path>; pipeline: <utility> | <utility> [| ...] with per-stage < > >> redirection; control: if CMD; then CMD; [elif CMD; then CMD;]... [else CMD;] fi, case WORD in PATTERN) CMD;; ... esac, while CMD; do CMD; done; for NAME in WORDS; do CMD; done; until CMD; do CMD; done; break/continue; functions: NAME() { CMD; } with positional args, return, call redirection; set --, $*/$@ and $(command) substitution\n";

static int execute_line(char *line) {
    shell_redirect_append = 0;
    if (shell_find_unescaped(line, '|') != 0) {
        int result = run_pipeline(line);
        shell_last_status = result == 0 ? 0 : 1;
        return shell_last_status;
    }
    char *command = line;
    char *redirect = 0;
    char *input = 0;
    char *redirection = shell_find_unescaped(line, '>');
    if (redirection != 0) {
        int append = redirection[1] == '>';
        *redirection = 0;
        if (append) {
            redirection[1] = 0;
        }
        shell_redirect_append = append;
        redirect = shell_skip_separators(redirection + (append ? 2 : 1));
        shell_trim_trailing_separators(redirect);
        if (*redirect == 0) {
            command_error("redirection");
            shell_last_status = 1;
            return 1;
        }
        shell_decode_in_place(redirect);
    }
    char *input_marker = shell_find_unescaped(command, '<');
    if (input_marker != 0) {
        *input_marker = 0;
        input = shell_skip_separators(input_marker + 1);
        shell_trim_trailing_separators(input);
        if (*input == 0) {
            command_error("redirection");
            shell_last_status = 1;
            return 1;
        }
        shell_decode_in_place(input);
    }
    command = shell_skip_separators(command);
    if (*command == 0) {
        return shell_last_status;
    }
    char assignment_names[MAX_ASSIGNMENTS][MAX_ASSIGNMENT_NAME];
    char assignment_values[MAX_ASSIGNMENTS][MAX_ASSIGNMENT_VALUE];
    int assignment_count = 0;
    char *command_start = 0;
    char *arguments = 0;
    char *scan = command;
    while (*scan != 0) {
        char *separator = shell_find_separator(scan);
        char separator_byte = *separator;
        *separator = 0;
        shell_decode_in_place(scan);
        char name[MAX_ASSIGNMENT_NAME];
        char value[MAX_ASSIGNMENT_VALUE];
        int assignment = shell_parse_assignment_word(scan, name, sizeof(name),
                                                      value, sizeof(value));
        if (assignment < 0) {
            command_error("assignment");
            return 1;
        }
        if (assignment == 1) {
            if (assignment_count >= MAX_ASSIGNMENTS) {
                command_error("assignment");
                return 1;
            }
            strcpy(assignment_names[assignment_count], name);
            strcpy(assignment_values[assignment_count], value);
            assignment_count++;
            if (separator_byte == 0) {
                scan = separator;
                break;
            }
            scan = shell_skip_separators(separator + 1);
            continue;
        }
        command_start = scan;
        arguments = separator_byte != 0
                        ? shell_skip_separators(separator + 1)
                        : separator;
        break;
    }
    if (command_start == 0) {
        if (assignment_count == 0) {
            return shell_last_status;
        }
        for (int index = 0; index < assignment_count; index++) {
            if (setenv(assignment_names[index], assignment_values[index], 1) != 0) {
                command_error("assignment");
                return 1;
            }
        }
        shell_last_status = 0;
        return 0;
    }
    command = command_start;
    if (*command == 0) {
        return shell_last_status;
    }
    char *saved_assignments[MAX_ASSIGNMENTS];
    for (int index = 0; index < MAX_ASSIGNMENTS; index++) {
        saved_assignments[index] = 0;
    }
    if (assignment_count != 0 &&
        !shell_apply_temporary_assignments(assignment_names, assignment_values,
                                            assignment_count, saved_assignments)) {
        command_error("assignment");
        return 1;
    }
    if (strcmp(command, "help") == 0) {
        print_text(shell_help);
        if (assignment_count != 0) {
            shell_restore_temporary_assignments(assignment_names,
                                                 saved_assignments,
                                                 assignment_count);
        }
        shell_last_status = 0;
        return 0;
    }
    if (shell_exit(command)) {
        shell_exit_requested = 1;
        if (assignment_count != 0) {
            shell_restore_temporary_assignments(assignment_names,
                                                 saved_assignments,
                                                 assignment_count);
        }
        shell_last_status = 0;
        return 0;
    }
    if (shell_has_function(command)) {
        int function_result = shell_call_function(command, arguments, redirect, input);
        if (assignment_count != 0) {
            shell_restore_temporary_assignments(assignment_names,
                                                 saved_assignments,
                                                 assignment_count);
        }
        shell_last_status = function_result & 0xff;
        return shell_last_status;
    }
    int result = run_builtin(command, arguments, redirect, input);
    if (result == -1) {
        result = run_external(command, arguments, redirect, input);
    }
    if (assignment_count != 0) {
        shell_restore_temporary_assignments(assignment_names, saved_assignments,
                                             assignment_count);
    }
    shell_last_status = result & 0xff;
    return shell_last_status;
}

static int shell_segment_keyword(const char *segment, const char *keyword,
                                 const char **rest) {
    size_t length = strlen(keyword);
    if (strncmp(segment, keyword, length) != 0) {
        return 0;
    }
    if (segment[length] != 0 && segment[length] != ' ' && segment[length] != '\t') {
        return 0;
    }
    if (rest != 0) {
        const char *text = segment + length;
        while (*text == ' ' || *text == '\t') {
            text++;
        }
        *rest = text;
    }
    return 1;
}

static int shell_execute_simple(const char *raw) {
    char expanded[2048];
    if (!expand_environment(raw, expanded, sizeof(expanded))) {
        command_error("expansion");
        shell_last_status = 1;
        return 1;
    }
    return execute_line(expanded);
}

static int shell_parse_function_header(const char *segment, char *name,
                                        size_t name_capacity, const char **body_rest) {
    const char *cursor = segment;
    if (!shell_name_start(*cursor)) {
        return 0;
    }
    size_t length = 0;
    while (shell_name_character(*cursor)) {
        if (length + 1 >= name_capacity) {
            return 0;
        }
        name[length++] = *cursor++;
    }
    name[length] = 0;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (*cursor != '(') {
        return 0;
    }
    cursor++;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (*cursor != ')') {
        return 0;
    }
    cursor++;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (*cursor != '{') {
        return 0;
    }
    cursor++;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (body_rest != 0) {
        *body_rest = cursor;
    }
    return 1;
}

static int shell_append_function_separator(char *body, size_t *used, size_t capacity,
                                           unsigned char operator) {
    const char *separator = operator == '&' ? "&&" : (operator == '|' ? "||" : ";");
    size_t length = strlen(separator);
    if (*used + length + 1 >= capacity) {
        return 0;
    }
    for (size_t index = 0; index < length; index++) {
        body[*used + index] = separator[index];
    }
    *used += length;
    body[*used] = 0;
    return 1;
}

static int shell_handle_function_definition(char **segments, unsigned char *operators,
                                            int count, int index, int execute,
                                            const char *name, const char *header_rest,
                                            int *next) {
    int close = -1;
    for (int cursor = index + 1; cursor < count; cursor++) {
        if (strcmp(segments[cursor], "}") == 0) {
            close = cursor;
            break;
        }
    }
    if (close < 0) {
        return 0;
    }
    if (!execute) {
        *next = close + 1;
        return 1;
    }
    char body[MAX_FUNCTION_BODY];
    size_t used = 0;
    body[0] = 0;
    int have = 0;
    if (header_rest[0] != 0) {
        size_t header_length = strlen(header_rest);
        if (header_length + 1 >= sizeof(body)) {
            return 0;
        }
        for (size_t i = 0; i < header_length; i++) {
            body[i] = header_rest[i];
        }
        used = header_length;
        body[used] = 0;
        have = 1;
    }
    for (int cursor = index + 1; cursor < close; cursor++) {
        if (have) {
            int previous = cursor == index + 1 ? index : cursor - 1;
            if (!shell_append_function_separator(body, &used, sizeof(body),
                                                  operators[previous])) {
                return 0;
            }
        }
        size_t segment_length = strlen(segments[cursor]);
        if (used + segment_length + 1 >= sizeof(body)) {
            return 0;
        }
        for (size_t i = 0; i < segment_length; i++) {
            body[used + i] = segments[cursor][i];
        }
        used += segment_length;
        body[used] = 0;
        have = 1;
    }
    struct shell_function *slot = 0;
    for (int cursor = 0; cursor < MAX_FUNCTIONS; cursor++) {
        if (shell_functions[cursor].used &&
            strcmp(shell_functions[cursor].name, name) == 0) {
            slot = &shell_functions[cursor];
            break;
        }
    }
    if (slot == 0) {
        for (int cursor = 0; cursor < MAX_FUNCTIONS; cursor++) {
            if (!shell_functions[cursor].used) {
                slot = &shell_functions[cursor];
                break;
            }
        }
        if (slot == 0) {
            return 0;
        }
        size_t name_length = strlen(name);
        if (name_length >= MAX_FUNCTION_NAME) {
            return 0;
        }
        for (size_t i = 0; i <= name_length; i++) {
            slot->name[i] = name[i];
        }
        slot->used = 1;
    }
    for (size_t i = 0; i <= used; i++) {
        slot->body[i] = body[i];
    }
    *next = close + 1;
    return 1;
}

static int shell_control_kind(const char *segment) {
    const char *rest = 0;
    if (shell_segment_keyword(segment, "if", &rest)) {
        return 1;
    }
    if (shell_segment_keyword(segment, "while", &rest)) {
        return 2;
    }
    if (shell_segment_keyword(segment, "fi", &rest) && rest[0] == 0) {
        return 3;
    }
    if (shell_segment_keyword(segment, "done", &rest) && rest[0] == 0) {
        return 4;
    }
    if (shell_segment_keyword(segment, "for", &rest)) {
        return 5;
    }
    if (shell_segment_keyword(segment, "until", &rest)) {
        return 6;
    }
    if (shell_segment_keyword(segment, "case", &rest)) {
        return 7;
    }
    if (shell_segment_keyword(segment, "esac", &rest) && rest[0] == 0) {
        return 8;
    }
    return 0;
}

struct shell_if_branch {
    int condition_index;
    int then_index;
};

struct shell_if_info {
    struct shell_if_branch branches[8];
    int branch_count;
    int else_index;
    int fi_index;
};

static int shell_scan_if(char **segments, int count, int index,
                         struct shell_if_info *info) {
    info->branch_count = 0;
    info->else_index = -1;
    info->fi_index = -1;
    if (index + 1 >= count) {
        return 0;
    }
    const char *rest = 0;
    if (!shell_segment_keyword(segments[index], "if", &rest) || rest[0] == 0) {
        return 0;
    }
    if (!shell_segment_keyword(segments[index + 1], "then", &rest)) {
        return 0;
    }
    info->branches[0].condition_index = index;
    info->branches[0].then_index = index + 1;
    info->branch_count = 1;
    char stack[MAX_COMMAND_SEGMENTS];
    int depth = 0;
    for (int cursor = index + 2; cursor < count; cursor++) {
        int kind = shell_control_kind(segments[cursor]);
        if (kind == 1 || kind == 2 || kind == 5 || kind == 6) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = kind == 1 ? 'i' : ((kind == 2 || kind == 6) ? 'w' : 'f');
            continue;
        }
        if (kind == 3) {
            if (depth == 0) {
                info->fi_index = cursor;
                return 1;
            }
            if (stack[depth - 1] != 'i') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 4) {
            if (depth == 0 || (stack[depth - 1] != 'w' && stack[depth - 1] != 'f')) {
                return 0;
            }
            depth--;
            continue;
        }
        if (depth == 0 && shell_segment_keyword(segments[cursor], "elif", &rest)) {
            if (info->else_index >= 0 || rest[0] == 0 ||
                info->branch_count >= (int)(sizeof(info->branches) / sizeof(info->branches[0]))) {
                return 0;
            }
            if (cursor + 1 >= count ||
                !shell_segment_keyword(segments[cursor + 1], "then", &rest)) {
                return 0;
            }
            info->branches[info->branch_count].condition_index = cursor;
            info->branches[info->branch_count].then_index = cursor + 1;
            info->branch_count++;
            cursor++;
            continue;
        }
        if (depth == 0 && shell_segment_keyword(segments[cursor], "else", &rest)) {
            if (info->else_index >= 0) {
                return 0;
            }
            info->else_index = cursor;
        }
    }
    return 0;
}
static char *shell_next_word(char **cursor) {
    char *cursor_value = *cursor;
    while (*cursor_value == ' ' || *cursor_value == '\t' || *cursor_value == '\r') {
        cursor_value++;
    }
    if (*cursor_value == 0) {
        *cursor = cursor_value;
        return 0;
    }
    char *start = cursor_value;
    int quote = 0;
    while (*cursor_value != 0) {
        char character = *cursor_value;
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
            }
            cursor_value++;
            continue;
        }
        if (quote == 2) {
            if (character == '\\' && cursor_value[1] != 0) {
                cursor_value += 2;
                continue;
            }
            if (character == '"') {
                quote = 0;
            }
            cursor_value++;
            continue;
        }
        if (character == '\'') {
            quote = 1;
            cursor_value++;
            continue;
        }
        if (character == '"') {
            quote = 2;
            cursor_value++;
            continue;
        }
        if (character == '\\') {
            cursor_value += cursor_value[1] != 0 ? 2 : 1;
            continue;
        }
        if (character == ' ' || character == '\t' || character == '\r' ||
            character == '\n') {
            break;
        }
        cursor_value++;
    }
    if (*cursor_value != 0) {
        *cursor_value = 0;
        cursor_value++;
    }
    *cursor = cursor_value;
    return start;
}

static int shell_parse_for_header(const char *segment, char *name,
                                  size_t name_capacity, char *words,
                                  size_t words_capacity) {
    const char *rest = 0;
    if (!shell_segment_keyword(segment, "for", &rest) || rest[0] == 0) {
        return 0;
    }
    char header[1024];
    size_t length = strlen(rest);
    if (length >= sizeof(header)) {
        return 0;
    }
    memcpy(header, rest, length);
    header[length] = 0;
    char *cursor = header;
    char *name_token = shell_next_word(&cursor);
    if (name_token == 0 || name_token[0] == 0 || strlen(name_token) >= name_capacity) {
        return 0;
    }
    memcpy(name, name_token, strlen(name_token) + 1);
    char *in_token = shell_next_word(&cursor);
    if (in_token == 0) {
        words[0] = 0;
        return 1;
    }
    if (strcmp(in_token, "in") != 0) {
        return 0;
    }
    cursor = shell_skip_separators(cursor);
    size_t words_length = strlen(cursor);
    if (words_length >= words_capacity) {
        return 0;
    }
    memcpy(words, cursor, words_length + 1);
    return 1;
}

static int shell_scan_for(char **segments, int count, int index,
                          int *do_index, int *done_index) {
    *done_index = -1;
    if (index + 1 >= count) {
        return 0;
    }
    const char *rest = 0;
    if (!shell_segment_keyword(segments[index + 1], "do", &rest)) {
        return 0;
    }
    *do_index = index + 1;
    char stack[MAX_COMMAND_SEGMENTS];
    int depth = 0;
    for (int cursor = index + 2; cursor < count; cursor++) {
        int kind = shell_control_kind(segments[cursor]);
        if (kind == 1 || kind == 2 || kind == 5 || kind == 6) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = kind == 1 ? 'i' : ((kind == 2 || kind == 6) ? 'w' : 'f');
            continue;
        }
        if (kind == 3) {
            if (depth == 0 || stack[depth - 1] != 'i') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 4) {
            if (depth == 0) {
                *done_index = cursor;
                return 1;
            }
            if (stack[depth - 1] != 'w' && stack[depth - 1] != 'f') {
                return 0;
            }
            depth--;
            continue;
        }
    }
    return 0;
}

static int shell_case_header_value(const char *segment, char *value,
                                   size_t value_capacity, char *inline_rest,
                                   size_t inline_capacity) {
    const char *rest = 0;
    if (!shell_segment_keyword(segment, "case", &rest)) {
        return 0;
    }
    char copy[1024];
    size_t length = strlen(rest);
    if (length >= sizeof(copy)) {
        return 0;
    }
    memcpy(copy, rest, length + 1);
    char *cursor = copy;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (*cursor == 0) {
        return 0;
    }
    char *word = cursor;
    int quote = 0;
    while (*cursor != 0) {
        char character = *cursor;
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (quote == 2) {
            if (character == '\\' && cursor[1] != 0) {
                cursor += 2;
                continue;
            }
            if (character == '"') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (character == '\'') {
            quote = 1;
            cursor++;
            continue;
        }
        if (character == '"') {
            quote = 2;
            cursor++;
            continue;
        }
        if (character == '\\' && cursor[1] != 0) {
            cursor += 2;
            continue;
        }
        if (character == ' ' || character == '\t') {
            break;
        }
        cursor++;
    }
    if (quote != 0 || cursor == word) {
        return 0;
    }
    if (*cursor != 0) {
        *cursor = 0;
        cursor++;
    }
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (strncmp(cursor, "in", 2) != 0) {
        return 0;
    }
    if (cursor[2] != 0 && cursor[2] != ' ' && cursor[2] != '\t') {
        return 0;
    }
    cursor += 2;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    size_t inline_length = strlen(cursor);
    if (inline_length >= inline_capacity) {
        return 0;
    }
    memcpy(inline_rest, cursor, inline_length + 1);
    char expanded[1024];
    if (!expand_environment(word, expanded, sizeof(expanded)) ||
        !shell_decode_word(expanded, value, value_capacity)) {
        return 0;
    }
    return 1;
}

static char *shell_case_find_unquoted(char *text, char target) {
    int quote = 0;
    char *cursor = text;
    while (*cursor != 0) {
        char character = *cursor;
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (quote == 2) {
            if (character == '\\' && cursor[1] != 0) {
                cursor += 2;
                continue;
            }
            if (character == '"') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (character == '\'') {
            quote = 1;
            cursor++;
            continue;
        }
        if (character == '"') {
            quote = 2;
            cursor++;
            continue;
        }
        if (character == '\\' && cursor[1] != 0) {
            cursor += 2;
            continue;
        }
        if (character == target) {
            return cursor;
        }
        cursor++;
    }
    return 0;
}

static int shell_case_split_pattern(char *text, char **pattern, char **command) {
    char *close = shell_case_find_unquoted(text, ')');
    if (close == 0) {
        return 0;
    }
    *close = 0;
    char *end = text + strlen(text);
    while (end > text && (end[-1] == ' ' || end[-1] == '\t')) {
        end--;
        *end = 0;
    }
    *pattern = text;
    *command = shell_skip_separators(close + 1);
    return 1;
}

static int shell_case_pattern_match(const char *pattern, const char *text) {
    while (*pattern != 0) {
        if (*pattern == SHELL_EMPTY) {
            pattern++;
            continue;
        }
        if (*pattern == SHELL_ESCAPE) {
            pattern++;
            if (*pattern == 0) {
                return *text == 0;
            }
            if (*text != *pattern) {
                return 0;
            }
            pattern++;
            text++;
            continue;
        }
        if (*pattern == '*') {
            while (*pattern == '*') {
                pattern++;
            }
            if (*pattern == 0) {
                return 1;
            }
            for (;;) {
                if (shell_case_pattern_match(pattern, text)) {
                    return 1;
                }
                if (*text == 0) {
                    return 0;
                }
                text++;
            }
        }
        if (*pattern == '?') {
            if (*text == 0) {
                return 0;
            }
            pattern++;
            text++;
            continue;
        }
        if (*pattern == '[') {
            const char *class_cursor = pattern + 1;
            int negate = 0;
            if (*class_cursor == '!' || *class_cursor == '^') {
                negate = 1;
                class_cursor++;
            }
            int matched = 0;
            int first = 1;
            const char *class_end = 0;
            while (*class_cursor != 0) {
                if (*class_cursor == ']' && !first) {
                    class_end = class_cursor + 1;
                    break;
                }
                first = 0;
                unsigned char low = (unsigned char)*class_cursor++;
                unsigned char high = low;
                if (*class_cursor == '-' && class_cursor[1] != 0 &&
                    class_cursor[1] != ']') {
                    high = (unsigned char)class_cursor[1];
                    class_cursor += 2;
                }
                if (*text != 0) {
                    unsigned char current = (unsigned char)*text;
                    if (current >= low && current <= high) {
                        matched = 1;
                    }
                }
            }
            if (class_end != 0) {
                if (*text == 0) {
                    return 0;
                }
                if ((matched != 0) == (negate != 0)) {
                    return 0;
                }
                pattern = class_end;
                text++;
                continue;
            }
        }
        if (*pattern != *text) {
            return 0;
        }
        pattern++;
        text++;
    }
    return *text == 0;
}

static int shell_case_pattern_list_matches(const char *patterns,
                                           const char *text) {
    char copy[1024];
    size_t length = strlen(patterns);
    if (length >= sizeof(copy)) {
        return -1;
    }
    memcpy(copy, patterns, length + 1);
    char *start = copy;
    for (;;) {
        char *separator = shell_case_find_unquoted(start, '|');
        if (separator != 0) {
            *separator = 0;
        }
        while (*start == ' ' || *start == '\t') {
            start++;
        }
        char *end = start + strlen(start);
        while (end > start && (end[-1] == ' ' || end[-1] == '\t')) {
            end--;
            *end = 0;
        }
        char expanded[1024];
        if (!expand_environment(start, expanded, sizeof(expanded))) {
            return -1;
        }
        if (shell_case_pattern_match(expanded, text)) {
            return 1;
        }
        if (separator == 0) {
            return 0;
        }
        start = separator + 1;
    }
}

static int shell_scan_case(char **segments, int count, int index,
                           int *esac_index) {
    char value[512];
    char inline_rest[1024];
    if (!shell_case_header_value(segments[index], value, sizeof(value),
                                 inline_rest, sizeof(inline_rest))) {
        return 0;
    }
    char stack[MAX_COMMAND_SEGMENTS];
    int depth = 0;
    for (int cursor = index + 1; cursor < count; cursor++) {
        int kind = shell_control_kind(segments[cursor]);
        if (kind == 7) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = 'c';
            continue;
        }
        if (kind == 8) {
            if (depth == 0) {
                *esac_index = cursor;
                return 1;
            }
            if (stack[depth - 1] != 'c') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 1 || kind == 2 || kind == 5 || kind == 6) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = kind == 1 ? 'i' : ((kind == 2 || kind == 6) ? 'w' : 'f');
            continue;
        }
        if (kind == 3) {
            if (depth == 0 || stack[depth - 1] != 'i') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 4) {
            if (depth == 0 ||
                (stack[depth - 1] != 'w' && stack[depth - 1] != 'f')) {
                return 0;
            }
            depth--;
            continue;
        }
    }
    return 0;
}

static int shell_case_branch_end(char **segments, unsigned char *operators,
                                 int esac_index, int pattern_index,
                                 int body_start, int *terminator) {
    if (operators[pattern_index] == ':') {
        *terminator = pattern_index;
        return 1;
    }
    char stack[MAX_COMMAND_SEGMENTS];
    int depth = 0;
    for (int cursor = body_start; cursor < esac_index; cursor++) {
        int kind = shell_control_kind(segments[cursor]);
        if (kind == 7) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = 'c';
            continue;
        }
        if (kind == 8) {
            if (depth == 0 || stack[depth - 1] != 'c') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 1 || kind == 2 || kind == 5 || kind == 6) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = kind == 1 ? 'i' : ((kind == 2 || kind == 6) ? 'w' : 'f');
            continue;
        }
        if (kind == 3) {
            if (depth == 0 || stack[depth - 1] != 'i') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 4) {
            if (depth == 0 ||
                (stack[depth - 1] != 'w' && stack[depth - 1] != 'f')) {
                return 0;
            }
            depth--;
            continue;
        }
        if (depth == 0 && operators[cursor] == ':') {
            *terminator = cursor;
            return 1;
        }
    }
    *terminator = esac_index - 1;
    return 1;
}

static int shell_execute_if(char **segments, unsigned char *operators, int count,
                            int index, int *next);
static int shell_execute_while(char **segments, unsigned char *operators, int count,
                               int index, int *next);
static int shell_execute_for(char **segments, unsigned char *operators, int count,
                             int index, int *next);
static int shell_execute_until(char **segments, unsigned char *operators, int count,
                               int index, int *next);
static int shell_execute_case(char **segments, unsigned char *operators, int count,
                              int index, int *next);

static int shell_scan_while(char **segments, int count, int index,
                            int *do_index, int *done_index) {
    *done_index = -1;
    if (index + 1 >= count) {
        return 0;
    }
    const char *rest = 0;
    if (!shell_segment_keyword(segments[index + 1], "do", &rest)) {
        return 0;
    }
    *do_index = index + 1;
    char stack[MAX_COMMAND_SEGMENTS];
    int depth = 0;
    for (int cursor = index + 2; cursor < count; cursor++) {
        int kind = shell_control_kind(segments[cursor]);
        if (kind == 1 || kind == 2 || kind == 5 || kind == 6) {
            if (depth >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            stack[depth++] = kind == 1 ? 'i' : ((kind == 2 || kind == 6) ? 'w' : 'f');
            continue;
        }
        if (kind == 3) {
            if (depth == 0 || stack[depth - 1] != 'i') {
                return 0;
            }
            depth--;
            continue;
        }
        if (kind == 4) {
            if (depth == 0) {
                *done_index = cursor;
                return 1;
            }
            if (stack[depth - 1] != 'w' && stack[depth - 1] != 'f') {
                return 0;
            }
            depth--;
            continue;
        }
    }
    return 0;
}

static int shell_execute_range(char **segments, unsigned char *operators,
                               int start, int end, int *status) {
    int current = *status;
    unsigned char previous = 0;
    int index = start;
    while (index < end) {
        if (shell_break_requested || shell_continue_requested ||
            shell_return_requested) {
            break;
        }
        int should_run = index == start || previous == ';' || previous == ':' ||
                         (previous == '&' && current == 0) ||
                         (previous == '|' && current != 0);
        char function_name[MAX_FUNCTION_NAME];
        const char *function_rest = 0;
        int is_function = shell_parse_function_header(segments[index], function_name,
                                                      sizeof(function_name),
                                                      &function_rest);
        int next = index + 1;
        if (is_function) {
            if (!shell_handle_function_definition(segments, operators, end, index,
                                                  should_run, function_name,
                                                  function_rest, &next)) {
                command_error("function");
                next = end;
            }
        } else {
        const char *rest = 0;
        int is_if = shell_segment_keyword(segments[index], "if", &rest);
        int is_while = !is_if && shell_segment_keyword(segments[index], "while", &rest);
        int is_for = !is_if && !is_while &&
                     shell_segment_keyword(segments[index], "for", &rest);
        int is_until = !is_if && !is_while && !is_for &&
                       shell_segment_keyword(segments[index], "until", &rest);
        int is_case = !is_if && !is_while && !is_for && !is_until &&
                      shell_segment_keyword(segments[index], "case", &rest);
        if (is_if || is_while || is_for || is_until || is_case) {
            if (should_run) {
                if (is_if) {
                    current = shell_execute_if(segments, operators, end, index, &next);
                } else if (is_while) {
                    current = shell_execute_while(segments, operators, end, index, &next);
                } else if (is_for) {
                    current = shell_execute_for(segments, operators, end, index, &next);
                } else if (is_until) {
                    current = shell_execute_until(segments, operators, end, index, &next);
                } else {
                    current = shell_execute_case(segments, operators, end, index, &next);
                }
            } else {
                struct shell_if_info if_info;
                int fi_index = 0;
                int do_index = 0;
                int done_index = 0;
                int esac_index = 0;
                int ok = 0;
                if (is_if) {
                    ok = shell_scan_if(segments, end, index, &if_info);
                    if (ok) {
                        fi_index = if_info.fi_index;
                    }
                } else if (is_while || is_until) {
                    ok = shell_scan_while(segments, end, index, &do_index, &done_index);
                } else if (is_case) {
                    ok = shell_scan_case(segments, end, index, &esac_index);
                } else {
                    ok = shell_scan_for(segments, end, index, &do_index, &done_index);
                }
                if (!ok) {
                    command_error(is_if ? "if" : (is_while ? "while" : (is_for ? "for" : (is_until ? "until" : "case"))));
                    next = end;
                } else {
                    next = (is_if ? fi_index : (is_case ? esac_index : done_index)) + 1;
                }
            }
        } else if (should_run && segments[index][0] != 0) {
            current = shell_execute_simple(segments[index]);
        }
        }
        if (next <= index) {
            next = index + 1;
        }
        previous = operators[next - 1];
        index = next;
        if (shell_exit_requested || shell_break_requested ||
            shell_continue_requested || shell_return_requested) {
            break;
        }
    }
    *status = current;
    return current;
}

static int shell_execute_case(char **segments, unsigned char *operators, int count,
                              int index, int *next) {
    char value[512];
    char inline_rest[1024];
    int esac_index = 0;
    if (!shell_case_header_value(segments[index], value, sizeof(value),
                                 inline_rest, sizeof(inline_rest)) ||
        !shell_scan_case(segments, count, index, &esac_index)) {
        command_error("case");
        *next = count;
        shell_last_status = 1;
        return 1;
    }
    int status = 0;
    int matched = 0;
    int cursor = index + 1;
    int inline_pending = inline_rest[0] != 0;
    while (!matched) {
        int pattern_index = 0;
        int body_start = 0;
        int terminator = 0;
        char *pattern_text = 0;
        char *command_text = 0;
        if (inline_pending) {
            inline_pending = 0;
            pattern_index = index;
            body_start = index + 1;
            if (!shell_case_split_pattern(inline_rest, &pattern_text, &command_text) ||
                !shell_case_branch_end(segments, operators, esac_index, pattern_index,
                                       body_start, &terminator)) {
                command_error("case");
                *next = esac_index + 1;
                shell_last_status = 1;
                return 1;
            }
        } else {
            while (cursor < esac_index && segments[cursor][0] == 0) {
                cursor++;
            }
            if (cursor >= esac_index) {
                break;
            }
            if (shell_segment_keyword(segments[cursor], "esac", 0)) {
                break;
            }
            pattern_index = cursor;
            body_start = cursor + 1;
            if (!shell_case_split_pattern(segments[cursor], &pattern_text, &command_text) ||
                !shell_case_branch_end(segments, operators, esac_index, pattern_index,
                                       body_start, &terminator)) {
                command_error("case");
                *next = esac_index + 1;
                shell_last_status = 1;
                return 1;
            }
        }
        int branch_matches = shell_case_pattern_list_matches(pattern_text, value);
        if (branch_matches < 0) {
            command_error("case");
            *next = esac_index + 1;
            shell_last_status = 1;
            return 1;
        }
        cursor = terminator + 1;
        if (branch_matches) {
            matched = 1;
            if (command_text[0] != 0) {
                status = shell_execute_simple(command_text);
                if (shell_exit_requested || shell_break_requested ||
                    shell_continue_requested || shell_return_requested) {
                    break;
                }
            }
            shell_execute_range(segments, operators, body_start, terminator + 1,
                                &status);
            break;
        }
    }
    *next = esac_index + 1;
    shell_last_status = status & 0xff;
    return shell_last_status;
}

static int shell_execute_if(char **segments, unsigned char *operators, int count,
                            int index, int *next) {
    struct shell_if_info info;
    if (!shell_scan_if(segments, count, index, &info)) {
        command_error("if");
        shell_last_status = 1;
        *next = count;
        return 1;
    }
    int status = 0;
    int executed = 0;
    for (int branch = 0; branch < info.branch_count; branch++) {
        const char *condition = 0;
        const char *keyword = branch == 0 ? "if" : "elif";
        if (!shell_segment_keyword(segments[info.branches[branch].condition_index],
                                   keyword, &condition)) {
            command_error("if");
            *next = count;
            return 1;
        }
        int condition_status = shell_execute_simple(condition);
        if (shell_exit_requested || shell_break_requested ||
            shell_continue_requested || shell_return_requested) {
            status = condition_status;
            break;
        }
        if (condition_status != 0) {
            continue;
        }
        executed = 1;
        const char *then_rest = 0;
        shell_segment_keyword(segments[info.branches[branch].then_index],
                              "then", &then_rest);
        if (then_rest[0] != 0) {
            status = shell_execute_simple(then_rest);
            if (shell_exit_requested || shell_break_requested ||
                shell_continue_requested || shell_return_requested) {
                break;
            }
        }
        int body_end = branch + 1 < info.branch_count
                           ? info.branches[branch + 1].condition_index
                           : (info.else_index >= 0 ? info.else_index : info.fi_index);
        shell_execute_range(segments, operators,
                            info.branches[branch].then_index + 1,
                            body_end, &status);
        break;
    }
    if (!executed && info.else_index >= 0 && !shell_exit_requested &&
        !shell_break_requested && !shell_continue_requested &&
        !shell_return_requested) {
        const char *else_rest = 0;
        shell_segment_keyword(segments[info.else_index], "else", &else_rest);
        if (else_rest[0] != 0) {
            status = shell_execute_simple(else_rest);
        }
        if (!shell_exit_requested && !shell_break_requested &&
            !shell_continue_requested && !shell_return_requested) {
            shell_execute_range(segments, operators, info.else_index + 1,
                                info.fi_index, &status);
        }
    }
    *next = info.fi_index + 1;
    shell_last_status = status & 0xff;
    return status;
}

static int shell_execute_while(char **segments, unsigned char *operators, int count,
                               int index, int *next) {
    const char *condition = 0;
    if (!shell_segment_keyword(segments[index], "while", &condition) ||
        condition[0] == 0) {
        command_error("while");
        *next = count;
        return 1;
    }
    int do_index = 0;
    int done_index = 0;
    if (!shell_scan_while(segments, count, index, &do_index, &done_index)) {
        command_error("while");
        *next = count;
        return 1;
    }
    const char *do_rest = 0;
    shell_segment_keyword(segments[do_index], "do", &do_rest);
    int status = 0;
    for (;;) {
        if (shell_execute_simple(condition) != 0) {
            break;
        }
        shell_loop_depth++;
        int iteration_status = 0;
        if (do_rest[0] != 0) {
            iteration_status = shell_execute_simple(do_rest);
        }
        if (!shell_break_requested && !shell_continue_requested &&
            !shell_return_requested) {
            shell_execute_range(segments, operators, do_index + 1, done_index,
                                &iteration_status);
        }
        shell_loop_depth--;
        status = iteration_status;
        if (shell_return_requested) {
            break;
        }
        if (shell_break_requested) {
            shell_break_requested = 0;
            shell_continue_requested = 0;
            break;
        }
        if (shell_continue_requested) {
            shell_continue_requested = 0;
            continue;
        }
        if (shell_exit_requested) {
            break;
        }
    }
    *next = done_index + 1;
    shell_last_status = status & 0xff;
    return status;
}

static int shell_execute_for(char **segments, unsigned char *operators, int count,
                             int index, int *next) {
    char name[96];
    char words[1024];
    if (!shell_parse_for_header(segments[index], name, sizeof(name), words,
                                sizeof(words))) {
        command_error("for");
        *next = count;
        return 1;
    }
    int do_index = 0;
    int done_index = 0;
    if (!shell_scan_for(segments, count, index, &do_index, &done_index)) {
        command_error("for");
        *next = count;
        return 1;
    }
    const char *do_rest = 0;
    shell_segment_keyword(segments[do_index], "do", &do_rest);
    char *cursor = words;
    int status = 0;
    for (;;) {
        char *token = shell_next_word(&cursor);
        if (token == 0) {
            break;
        }
        char expanded[512];
        char value[512];
        if (!expand_environment(token, expanded, sizeof(expanded)) ||
            !shell_decode_word(expanded, value, sizeof(value))) {
            command_error("for");
            *next = done_index + 1;
            return 1;
        }
        if (setenv(name, value, 1) != 0) {
            command_error("for");
            *next = done_index + 1;
            return 1;
        }
        shell_loop_depth++;
        int iteration_status = 0;
        if (do_rest[0] != 0) {
            iteration_status = shell_execute_simple(do_rest);
        }
        if (!shell_break_requested && !shell_continue_requested &&
            !shell_return_requested) {
            shell_execute_range(segments, operators, do_index + 1, done_index,
                                &iteration_status);
        }
        shell_loop_depth--;
        status = iteration_status;
        if (shell_return_requested) {
            break;
        }
        if (shell_break_requested) {
            shell_break_requested = 0;
            shell_continue_requested = 0;
            break;
        }
        if (shell_continue_requested) {
            shell_continue_requested = 0;
            continue;
        }
        if (shell_exit_requested) {
            break;
        }
    }
    *next = done_index + 1;
    shell_last_status = status & 0xff;
    return status;
}

static int shell_execute_until(char **segments, unsigned char *operators, int count,
                               int index, int *next) {
    const char *condition = 0;
    if (!shell_segment_keyword(segments[index], "until", &condition) ||
        condition[0] == 0) {
        command_error("until");
        *next = count;
        return 1;
    }
    int do_index = 0;
    int done_index = 0;
    if (!shell_scan_while(segments, count, index, &do_index, &done_index)) {
        command_error("until");
        *next = count;
        return 1;
    }
    const char *do_rest = 0;
    shell_segment_keyword(segments[do_index], "do", &do_rest);
    int status = 0;
    for (;;) {
        if (shell_execute_simple(condition) == 0) {
            break;
        }
        shell_loop_depth++;
        int iteration_status = 0;
        if (do_rest[0] != 0) {
            iteration_status = shell_execute_simple(do_rest);
        }
        if (!shell_break_requested && !shell_continue_requested &&
            !shell_return_requested) {
            shell_execute_range(segments, operators, do_index + 1, done_index,
                                &iteration_status);
        }
        shell_loop_depth--;
        status = iteration_status;
        if (shell_return_requested) {
            break;
        }
        if (shell_break_requested) {
            shell_break_requested = 0;
            shell_continue_requested = 0;
            break;
        }
        if (shell_continue_requested) {
            shell_continue_requested = 0;
            continue;
        }
        if (shell_exit_requested) {
            break;
        }
    }
    *next = done_index + 1;
    shell_last_status = status & 0xff;
    return status;
}

static int shell_skip_control(char **segments, int count, int index,
                              unsigned char *operators, int *next) {
    const char *rest = 0;
    struct shell_if_info if_info;
    int fi_index = 0;
    int do_index = 0;
    int done_index = 0;
    if (shell_segment_keyword(segments[index], "if", &rest)) {
        if (!shell_scan_if(segments, count, index, &if_info)) {
            command_error("if");
            *next = count;
            return 1;
        }
        *next = if_info.fi_index + 1;
        (void)operators;
        return 0;
    }
    if (shell_segment_keyword(segments[index], "while", &rest)) {
        if (!shell_scan_while(segments, count, index, &do_index, &done_index)) {
            command_error("while");
            *next = count;
            return 1;
        }
        *next = done_index + 1;
        (void)operators;
        return 0;
    }
    if (shell_segment_keyword(segments[index], "for", &rest)) {
        if (!shell_scan_for(segments, count, index, &do_index, &done_index)) {
            command_error("for");
            *next = count;
            return 1;
        }
        *next = done_index + 1;
        (void)operators;
        return 0;
    }
    if (shell_segment_keyword(segments[index], "until", &rest)) {
        if (!shell_scan_while(segments, count, index, &do_index, &done_index)) {
            command_error("until");
            *next = count;
            return 1;
        }
        *next = done_index + 1;
        (void)operators;
        return 0;
    }
    if (shell_segment_keyword(segments[index], "case", &rest)) {
        int esac_index = 0;
        if (!shell_scan_case(segments, count, index, &esac_index)) {
            command_error("case");
            *next = count;
            return 1;
        }
        *next = esac_index + 1;
        (void)operators;
        return 0;
    }
    *next = index + 1;
    return 0;
}

static int shell_normalize_segments(char **segments, unsigned char *operators,
                                     int *count) {
    char *normalized[MAX_COMMAND_SEGMENTS];
    unsigned char normalized_operators[MAX_COMMAND_SEGMENTS];
    int output = 0;
    for (int index = 0; index < *count; index++) {
        const char *rest = 0;
        int keyword = (shell_segment_keyword(segments[index], "then", &rest) ||
                       shell_segment_keyword(segments[index], "else", &rest) ||
                       shell_segment_keyword(segments[index], "do", &rest)) &&
                      rest[0] != 0;
        if (keyword) {
            if (output + 1 >= MAX_COMMAND_SEGMENTS) {
                command_error("commands");
                return 0;
            }
            size_t keyword_length = (size_t)(rest - segments[index]);
            while (keyword_length > 0 &&
                   (segments[index][keyword_length - 1] == ' ' ||
                    segments[index][keyword_length - 1] == '\t')) {
                keyword_length--;
            }
            segments[index][keyword_length] = 0;
            normalized[output] = segments[index];
            normalized_operators[output++] = ';';
            normalized[output] = (char *)rest;
            normalized_operators[output++] = operators[index];
        } else {
            if (output >= MAX_COMMAND_SEGMENTS) {
                command_error("commands");
                return 0;
            }
            normalized[output] = segments[index];
            normalized_operators[output++] = operators[index];
        }
    }
    for (int index = 0; index < output; index++) {
        segments[index] = normalized[index];
        operators[index] = normalized_operators[index];
    }
    *count = output;
    return 1;
}

static int shell_split_raw(char *text, char **segments, unsigned char *operators,
                           int *count) {
    int output = 0;
    char *start = text;
    char *cursor = text;
    int quote = 0;
    int at_word_start = 1;
    while (*cursor != 0) {
        char character = *cursor;
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (quote == 2) {
            if (character == '\\' && cursor[1] != 0) {
                cursor += 2;
                continue;
            }
            if (character == '"') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (character == '\'') {
            quote = 1;
            at_word_start = 0;
            cursor++;
            continue;
        }
        if (character == '"') {
            quote = 2;
            at_word_start = 0;
            cursor++;
            continue;
        }
        if (character == '\\') {
            cursor += cursor[1] != 0 ? 2 : 1;
            at_word_start = 0;
            continue;
        }
        if (character == '#' && at_word_start) {
            if (cursor > start) {
                if (output >= MAX_COMMAND_SEGMENTS) {
                    return 0;
                }
                *cursor = 0;
                segments[output] = start;
                operators[output] = ';';
                output++;
            }
            while (*cursor != 0 && *cursor != '\n') {
                cursor++;
            }
            if (*cursor == '\n') {
                cursor++;
            }
            start = cursor;
            at_word_start = 1;
            continue;
        }
        if (character == ';' && cursor[1] == ';') {
            if (output >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            *cursor = 0;
            segments[output] = start;
            operators[output] = ':';
            output++;
            cursor += 2;
            start = cursor;
            at_word_start = 1;
            continue;
        }
        if (character == '\n' || character == ';' ||
            (character == '&' && cursor[1] == '&') ||
            (character == '|' && cursor[1] == '|')) {
            if (output >= MAX_COMMAND_SEGMENTS) {
                return 0;
            }
            unsigned char operator = ';';
            int width = 1;
            if (character == '&') {
                operator = '&';
                width = 2;
            } else if (character == '|') {
                operator = '|';
                width = 2;
            }
            *cursor = 0;
            segments[output] = start;
            operators[output] = operator;
            output++;
            cursor += width;
            start = cursor;
            at_word_start = 1;
            continue;
        }
        if (character == ' ' || character == '\t' || character == '\r') {
            at_word_start = 1;
            cursor++;
            continue;
        }
        if (character == '|') {
            at_word_start = 1;
            cursor++;
            continue;
        }
        at_word_start = 0;
        cursor++;
    }
    if (output >= MAX_COMMAND_SEGMENTS) {
        return 0;
    }
    segments[output] = start;
    operators[output] = 0;
    output++;
    *count = output;
    return 1;
}

static int execute_raw_list(char *line) {
    char *segments[MAX_COMMAND_SEGMENTS];
    unsigned char operators[MAX_COMMAND_SEGMENTS];
    int count = 0;
    if (!shell_split_raw(line, segments, operators, &count)) {
        command_error("commands");
        shell_last_status = 1;
        return 1;
    }
    for (int index = 0; index < count; index++) {
        segments[index] = shell_skip_separators(segments[index]);
        shell_trim_trailing_separators(segments[index]);
    }
    if (!shell_normalize_segments(segments, operators, &count)) {
        shell_last_status = 1;
        return 1;
    }
    int status = shell_last_status;
    shell_execute_range(segments, operators, 0, count, &status);
    shell_last_status = status & 0xff;
    return shell_last_status;
}

static int execute_text(const char *text) {
    char raw[4096];
    size_t length = strlen(text);
    if (length >= sizeof(raw)) {
        command_error("expansion");
        shell_last_status = 1;
        return 1;
    }
    memcpy(raw, text, length);
    raw[length] = 0;
    return execute_raw_list(raw);
}

static int shell_call_function(const char *name, const char *arguments,
                               const char *redirect, const char *input) {
    struct shell_function *function = 0;
    for (int index = 0; index < MAX_FUNCTIONS; index++) {
        if (shell_functions[index].used &&
            strcmp(shell_functions[index].name, name) == 0) {
            function = &shell_functions[index];
            break;
        }
    }
    if (function == 0) {
        command_error(name);
        return 1;
    }
    char values[MAX_POSITIONAL][MAX_POSITIONAL_LENGTH];
    int value_count = 0;
    char copy[512];
    size_t argument_length = strlen(arguments);
    if (argument_length >= sizeof(copy)) {
        command_error(name);
        return 1;
    }
    memcpy(copy, arguments, argument_length + 1);
    char *cursor = copy;
    while (*cursor != 0) {
        cursor = shell_skip_separators(cursor);
        if (*cursor == 0) {
            break;
        }
        char *end = shell_find_separator(cursor);
        char saved = *end;
        *end = 0;
        char decoded[128];
        if (!shell_decode_word(cursor, decoded, sizeof(decoded))) {
            command_error(name);
            return 1;
        }
        if (value_count < MAX_POSITIONAL) {
            size_t length = strlen(decoded);
            if (length >= MAX_POSITIONAL_LENGTH) {
                length = MAX_POSITIONAL_LENGTH - 1;
            }
            memcpy(values[value_count], decoded, length);
            values[value_count][length] = 0;
            value_count++;
        }
        if (saved == 0) {
            break;
        }
        cursor = end + 1;
    }
    int saved_input = -1;
    int saved_output = -1;
    if (!shell_apply_redirects(name, redirect, input, &saved_input,
                               &saved_output)) {
        return 1;
    }
    char saved_values[MAX_POSITIONAL][MAX_POSITIONAL_LENGTH];
    int saved_count = shell_positional_count;
    for (int index = 0; index < saved_count; index++) {
        for (size_t byte = 0; byte < MAX_POSITIONAL_LENGTH; byte++) {
            saved_values[index][byte] = shell_positional[index][byte];
        }
    }
    shell_positional_count = value_count;
    for (int index = 0; index < value_count; index++) {
        for (size_t byte = 0; byte < MAX_POSITIONAL_LENGTH; byte++) {
            shell_positional[index][byte] = values[index][byte];
        }
    }
    shell_function_depth++;
    shell_return_requested = 0;
    shell_return_status = 0;
    execute_text(function->body);
    int status = shell_last_status;
    if (shell_return_requested) {
        status = shell_return_status;
        shell_return_requested = 0;
    }
    shell_function_depth--;
    shell_positional_count = saved_count;
    for (int index = 0; index < saved_count; index++) {
        for (size_t byte = 0; byte < MAX_POSITIONAL_LENGTH; byte++) {
            shell_positional[index][byte] = saved_values[index][byte];
        }
    }
    shell_restore_redirects(saved_input, saved_output);
    return status & 0xff;
}

static int shell_control_depth(const char *text) {
    int depth = 0;
    int quote = 0;
    int at_command_start = 1;
    const char *cursor = text;
    while (*cursor != 0) {
        char character = *cursor;
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (quote == 2) {
            if (character == '\\' && cursor[1] != 0) {
                cursor += 2;
                continue;
            }
            if (character == '"') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (character == '\n') {
            at_command_start = 1;
            cursor++;
            continue;
        }
        if (character == ' ' || character == '\t' || character == '\r') {
            cursor++;
            continue;
        }
        if (character == '#' && at_command_start) {
            while (*cursor != 0 && *cursor != '\n') {
                cursor++;
            }
            continue;
        }
        if (character == ';' || character == '|' || character == '&') {
            at_command_start = 1;
            cursor++;
            continue;
        }
        if (character == '\'') {
            quote = 1;
            at_command_start = 0;
            cursor++;
            continue;
        }
        if (character == '"') {
            quote = 2;
            at_command_start = 0;
            cursor++;
            continue;
        }
        if (character == '\\') {
            cursor += cursor[1] != 0 ? 2 : 1;
            at_command_start = 0;
            continue;
        }
        if (at_command_start) {
            const char *start = cursor;
            while (*cursor != 0 && *cursor != ' ' && *cursor != '\t' &&
                   *cursor != '\r' && *cursor != '\n' && *cursor != ';' &&
                   *cursor != '|' && *cursor != '&' && *cursor != '\'' &&
                   *cursor != '"' && *cursor != '\\') {
                cursor++;
            }
            size_t length = (size_t)(cursor - start);
            char after = *cursor;
            int delimiter = after == 0 || after == ' ' || after == '\t' ||
                            after == '\r' || after == '\n' || after == ';' ||
                            after == '|' || after == '&';
            if (delimiter && length == 2 && strncmp(start, "if", 2) == 0) {
                depth++;
            } else if (delimiter && length == 5 && strncmp(start, "while", 5) == 0) {
                depth++;
            } else if (delimiter && length == 3 && strncmp(start, "for", 3) == 0) {
                depth++;
            } else if (delimiter && length == 5 && strncmp(start, "until", 5) == 0) {
                depth++;
            } else if (delimiter && length == 2 && strncmp(start, "fi", 2) == 0) {
                depth--;
            } else if (delimiter && length == 4 && strncmp(start, "done", 4) == 0) {
                depth--;
            } else if (delimiter && length == 4 && strncmp(start, "case", 4) == 0) {
                depth++;
            } else if (delimiter && length == 4 && strncmp(start, "esac", 4) == 0) {
                depth--;
            }
            at_command_start = 0;
            continue;
        }
        cursor++;
    }
    return depth;
}

static int shell_brace_depth(const char *text) {
    int depth = 0;
    int quote = 0;
    int at_word_start = 1;
    const char *cursor = text;
    while (*cursor != 0) {
        char character = *cursor;
        if (quote == 1) {
            if (character == '\'') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (quote == 2) {
            if (character == '\\' && cursor[1] != 0) {
                cursor += 2;
                continue;
            }
            if (character == '"') {
                quote = 0;
            }
            cursor++;
            continue;
        }
        if (character == '\'') {
            quote = 1;
            at_word_start = 0;
            cursor++;
            continue;
        }
        if (character == '"') {
            quote = 2;
            at_word_start = 0;
            cursor++;
            continue;
        }
        if (character == '\\') {
            cursor += cursor[1] != 0 ? 2 : 1;
            at_word_start = 0;
            continue;
        }
        if (character == '\n') {
            at_word_start = 1;
            cursor++;
            continue;
        }
        if (character == ' ' || character == '\t' || character == '\r') {
            at_word_start = 1;
            cursor++;
            continue;
        }
        if (character == '#' && at_word_start) {
            while (*cursor != 0 && *cursor != '\n') {
                cursor++;
            }
            continue;
        }
        if (character == ';' || character == '|' || character == '&') {
            at_word_start = 1;
            cursor++;
            continue;
        }
        if ((character == '{' || character == '}') && at_word_start) {
            char next = cursor[1];
            if (next == 0 || next == ' ' || next == '\t' || next == '\r' ||
                next == '\n' || next == ';' || next == '|' || next == '&') {
                depth += character == '{' ? 1 : -1;
                at_word_start = 1;
                cursor++;
                continue;
            }
        }
        at_word_start = 0;
        cursor++;
    }
    return depth;
}

static int shell_run_file(const char *path, const char *label) {
    FILE *file = fopen(path, "r");
    if (file == 0) {
        command_error(label);
        return 1;
    }
    char block[4096];
    size_t block_length = 0;
    char line[512];
    int status = 0;
    while (fgets(line, sizeof(line), file) != 0) {
        size_t length = strlen(line);
        while (length > 0 && (line[length - 1] == '\n' || line[length - 1] == '\r')) {
            length--;
        }
        line[length] = 0;
        if (line[0] == 0) {
            continue;
        }
        if (block_length + length + 2 >= sizeof(block)) {
            fclose(file);
            command_error("block");
            return 1;
        }
        for (size_t index = 0; index < length; index++) {
            block[block_length++] = line[index];
        }
        block[block_length++] = '\n';
        block[block_length] = 0;
        if (shell_control_depth(block) > 0 || shell_brace_depth(block) > 0) {
            continue;
        }
        status = execute_text(block);
        shell_last_status = status;
        block_length = 0;
        if (shell_exit_requested) {
            break;
        }
    }
    if (block_length > 0) {
        fclose(file);
        command_error("block");
        return 1;
    }
    fclose(file);
    return status;
}

int main(int argc, char **argv) {
    if (argc >= 2) {
        if (strcmp(argv[1], "-c") == 0) {
            if (argc < 3) {
                command_error("sh");
                return 2;
            }
            if (argc > 3) {
                size_t length = strlen(argv[3]);
                if (length >= MAX_POSITIONAL_LENGTH) {
                    length = MAX_POSITIONAL_LENGTH - 1;
                }
                memcpy(shell_program_name, argv[3], length);
                shell_program_name[length] = 0;
                shell_positional_count = 0;
                for (int index = 4; index < argc && shell_positional_count < MAX_POSITIONAL;
                     index++) {
                    size_t item = strlen(argv[index]);
                    if (item >= MAX_POSITIONAL_LENGTH) {
                        item = MAX_POSITIONAL_LENGTH - 1;
                    }
                    memcpy(shell_positional[shell_positional_count], argv[index], item);
                    shell_positional[shell_positional_count][item] = 0;
                    shell_positional_count++;
                }
            }
            execute_text(argv[2]);
            return shell_exit_requested ? 0 : shell_last_status;
        }
        {
            size_t length = strlen(argv[1]);
            if (length >= MAX_POSITIONAL_LENGTH) {
                length = MAX_POSITIONAL_LENGTH - 1;
            }
            memcpy(shell_program_name, argv[1], length);
            shell_program_name[length] = 0;
            shell_positional_count = 0;
            for (int index = 2; index < argc && shell_positional_count < MAX_POSITIONAL; index++) {
                size_t item = strlen(argv[index]);
                if (item >= MAX_POSITIONAL_LENGTH) {
                    item = MAX_POSITIONAL_LENGTH - 1;
                }
                memcpy(shell_positional[shell_positional_count], argv[index], item);
                shell_positional[shell_positional_count][item] = 0;
                shell_positional_count++;
            }
        }
        return shell_run_file(argv[1], "sh");
    }
    print_text("capax-sh: ready\n");
    char input[128];
    char block[4096];
    size_t block_length = 0;
    for (;;) {
        print_text(block_length > 0 ? "> " : "capax-sh> ");
        ssize_t length = read(0, input, sizeof(input) - 1);
        if (length <= 0) {
            if (block_length > 0) {
                command_error("block");
            }
            return 1;
        }
        while (length > 0 && (input[length - 1] == '\n' || input[length - 1] == '\r')) {
            length--;
        }
        input[length] = 0;
        if (length == 0) {
            continue;
        }
        if (block_length + (size_t)length + 2 >= sizeof(block)) {
            block_length = 0;
            command_error("block");
            continue;
        }
        for (ssize_t index = 0; index < length; index++) {
            block[block_length++] = input[index];
        }
        block[block_length++] = '\n';
        block[block_length] = 0;
        if (shell_control_depth(block) > 0 || shell_brace_depth(block) > 0) {
            continue;
        }
        execute_text(block);
        block_length = 0;
        if (shell_exit_requested) {
            return 0;
        }
    }
}
