#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

static void print_text(const char *text) {
    write(1, text, strlen(text));
}

static int write_all(int fd, const char *buffer, size_t count) {
    while (count > 0) {
        ssize_t written = write(fd, buffer, count);
        if (written <= 0) {
            return -1;
        }
        buffer += (size_t)written;
        count -= (size_t)written;
    }
    return 0;
}

static int parse_decimal(const char *text, int *value) {
    int result = 0;
    int digits = 0;
    while (*text != 0) {
        if (*text < '0' || *text > '9') {
            return -1;
        }
        result = result * 10 + (*text - '0');
        text++;
        digits++;
    }
    if (digits == 0) {
        return -1;
    }
    *value = result;
    return 0;
}

static int append_text(char *buffer, int length, int capacity, const char *text) {
    while (*text != 0) {
        if (length + 1 >= capacity) {
            return length;
        }
        buffer[length++] = *text++;
    }
    return length;
}

static int append_decimal(char *buffer, int length, int capacity, unsigned long value) {
    char digits[24];
    int count = 0;
    do {
        digits[count++] = (char)('0' + (value % 10));
        value /= 10;
    } while (value != 0);
    while (count > 0) {
        if (length + 1 >= capacity) {
            return length;
        }
        buffer[length++] = digits[--count];
    }
    return length;
}

static int utility_echo(int argc, char **argv) {
    int first = 2;
    int newline = 1;
    if (argc > 2 && strcmp(argv[2], "-n") == 0) {
        first = 3;
        newline = 0;
    }
    char line[256];
    int length = 0;
    for (int i = first; i < argc; i++) {
        if (i > first) {
            length = append_text(line, length, (int)sizeof(line), " ");
        }
        length = append_text(line, length, (int)sizeof(line), argv[i]);
    }
    if (newline) {
        length = append_text(line, length, (int)sizeof(line), "\n");
    }
    write(1, line, (size_t)length);
    return 0;
}

static int utility_echoargs(int argc, char **argv) {
    char line[256];
    int length = 0;
    length = append_text(line, length, (int)sizeof(line), "capax-args: ");
    length = append_decimal(line, length, (int)sizeof(line), (unsigned long)(argc - 1));
    for (int i = 1; i < argc; i++) {
        length = append_text(line, length, (int)sizeof(line), " ");
        length = append_text(line, length, (int)sizeof(line), argv[i]);
    }
    length = append_text(line, length, (int)sizeof(line), "\n");
    write(1, line, (size_t)length);
    return 0;
}

static int utility_pwd(void) {
    char cwd[64];
    if (getcwd(cwd, sizeof(cwd)) == 0) {
        return 1;
    }
    print_text(cwd);
    print_text("\n");
    return 0;
}

static int utility_ls(int argc, char **argv) {
    const char *path = argc > 2 ? argv[2] : ".";
    DIR *directory = opendir(path);
    if (directory == 0) {
        print_text("capax-u: ls failed\n");
        return 1;
    }
    struct dirent *entry;
    while ((entry = readdir(directory)) != 0) {
        char line[64];
        int length = 0;
        length = append_text(line, length, (int)sizeof(line), entry->d_name);
        length = append_text(line, length, (int)sizeof(line), "\n");
        write(1, line, (size_t)length);
    }
    closedir(directory);
    return 0;
}

static int cat_fd(int fd) {
    char buffer[64];
    for (;;) {
        ssize_t length = read(fd, buffer, sizeof(buffer));
        if (length < 0) {
            return -1;
        }
        if (length == 0) {
            return 0;
        }
        if (write(1, buffer, (size_t)length) != length) {
            return -1;
        }
    }
}

static int utility_cat(int argc, char **argv) {
    if (argc < 3) {
        if (cat_fd(STDIN_FILENO) != 0) {
            print_text("capax-u: cat failed\n");
            return 1;
        }
        return 0;
    }
    for (int index = 2; index < argc; index++) {
        int fd = open(argv[index], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: cat failed\n");
            return 1;
        }
        int result = cat_fd(fd);
        if (close(fd) != 0) {
            result = -1;
        }
        if (result != 0) {
            print_text("capax-u: cat failed\n");
            return 1;
        }
    }
    return 0;
}

static int utility_wc(int argc, char **argv) {
    int show_lines = 1;
    int show_words = 1;
    int show_bytes = 1;
    int option_seen = 0;
    int selected_lines = 0;
    int selected_words = 0;
    int selected_bytes = 0;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        option_seen = 1;
        for (size_t letter = 1; argv[index][letter] != 0; letter++) {
            if (argv[index][letter] == 'l') {
                selected_lines = 1;
            } else if (argv[index][letter] == 'w') {
                selected_words = 1;
            } else if (argv[index][letter] == 'c') {
                selected_bytes = 1;
            } else {
                print_text("capax-u: wc failed\n");
                return 1;
            }
        }
        index++;
    }
    if (option_seen) {
        show_lines = selected_lines;
        show_words = selected_words;
        show_bytes = selected_bytes;
    }
    int fd = STDIN_FILENO;
    if (index < argc) {
        fd = open(argv[index], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: wc failed\n");
            return 1;
        }
    }
    unsigned long lines = 0;
    unsigned long words = 0;
    unsigned long bytes = 0;
    int in_word = 0;
    char buffer[128];
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            if (fd != STDIN_FILENO) {
                close(fd);
            }
            print_text("capax-u: wc failed\n");
            return 1;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t i = 0; i < count; i++) {
            char character = buffer[i];
            bytes++;
            if (character == '\n') {
                lines++;
            }
            if (character == ' ' || character == '\t' ||
                character == '\n' || character == '\r') {
                in_word = 0;
            } else if (!in_word) {
                in_word = 1;
                words++;
            }
        }
    }
    if (fd != STDIN_FILENO) {
        close(fd);
    }
    char line[80];
    int length = 0;
    int printed = 0;
    if (show_lines) {
        length = append_decimal(line, length, (int)sizeof(line), lines);
        printed = 1;
    }
    if (show_words) {
        if (printed) {
            length = append_text(line, length, (int)sizeof(line), " ");
        }
        length = append_decimal(line, length, (int)sizeof(line), words);
        printed = 1;
    }
    if (show_bytes) {
        if (printed) {
            length = append_text(line, length, (int)sizeof(line), " ");
        }
        length = append_decimal(line, length, (int)sizeof(line), bytes);
    }
    length = append_text(line, length, (int)sizeof(line), "\n");
    if (write_all(1, line, (size_t)length) != 0) {
        return 1;
    }
    return 0;
}

static int utility_head(int argc, char **argv) {
    int count = 10;
    int index = 2;
    if (argc > 2 && strcmp(argv[2], "-n") == 0) {
        if (argc < 4 || parse_decimal(argv[3], &count) != 0 || count < 0) {
            print_text("capax-u: head failed\n");
            return 1;
        }
        index = 4;
    }
    int fd = STDIN_FILENO;
    if (index < argc) {
        fd = open(argv[index], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: head failed\n");
            return 1;
        }
    }
    char buffer[128];
    while (count > 0) {
        ssize_t available = read(fd, buffer, sizeof(buffer));
        if (available < 0) {
            close(fd);
            print_text("capax-u: head failed\n");
            return 1;
        }
        if (available == 0) {
            break;
        }
        ssize_t emit = 0;
        while (emit < available && count > 0) {
            if (buffer[emit] == '\n') {
                count--;
            }
            emit++;
        }
        if (emit > 0 && write_all(1, buffer, (size_t)emit) != 0) {
            close(fd);
            return 1;
        }
    }
    if (fd != STDIN_FILENO) {
        close(fd);
    }
    return 0;
}

static int contains(const char *text, const char *pattern) {
    if (*pattern == 0) {
        return 1;
    }
    while (*text != 0) {
        const char *left = text;
        const char *right = pattern;
        while (*left != 0 && *right != 0 && *left == *right) {
            left++;
            right++;
        }
        if (*right == 0) {
            return 1;
        }
        text++;
    }
    return 0;
}

static int utility_grep(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: grep failed\n");
        return 1;
    }
    const char *pattern = argv[2];
    int fd = STDIN_FILENO;
    if (argc > 3) {
        fd = open(argv[3], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: grep failed\n");
            return 1;
        }
    }
    char line[256];
    int length = 0;
    char buffer[128];
    int matched = 0;
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            close(fd);
            print_text("capax-u: grep failed\n");
            return 1;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t i = 0; i < count; i++) {
            char character = buffer[i];
            if (character == '\n') {
                line[length] = 0;
                if (contains(line, pattern)) {
                    line[length] = '\n';
                    if (write_all(1, line, (size_t)length + 1) != 0) {
                        close(fd);
                        return 1;
                    }
                    matched = 1;
                }
                length = 0;
            } else if (length < (int)sizeof(line) - 1) {
                line[length++] = character;
            }
        }
    }
    if (length > 0) {
        line[length] = 0;
        if (contains(line, pattern)) {
            line[length] = '\n';
            if (write_all(1, line, (size_t)length + 1) != 0) {
                close(fd);
                return 1;
            }
            matched = 1;
        }
    }
    if (fd != STDIN_FILENO) {
        close(fd);
    }
    return matched ? 0 : 1;
}

static int utility_touch(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: touch failed\n");
        return 1;
    }
    int fd = open(argv[2], O_WRONLY | O_CREAT);
    if (fd < 0) {
        print_text("capax-u: touch failed\n");
        return 1;
    }
    close(fd);
    return 0;
}

static int make_directories(const char *path) {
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

static int utility_mkdir(int argc, char **argv) {
    if (argc >= 4 && strcmp(argv[2], "-p") == 0) {
        if (make_directories(argv[3]) != 0) {
            print_text("capax-u: mkdir failed\n");
            return 1;
        }
        return 0;
    }
    if (argc < 3 || mkdir(argv[2], 0755) != 0) {
        print_text("capax-u: mkdir failed\n");
        return 1;
    }
    return 0;
}

static int utility_rmdir(int argc, char **argv) {
    if (argc < 3 || rmdir(argv[2]) != 0) {
        print_text("capax-u: rmdir failed\n");
        return 1;
    }
    return 0;
}

static int remove_tree(const char *path) {
    struct stat info;
    if (stat(path, &info) != 0) {
        return -1;
    }
    if ((info.st_mode & S_IFMT) != S_IFDIR) {
        return unlink(path);
    }
    for (;;) {
        DIR *directory = opendir(path);
        if (directory == 0) {
            return -1;
        }
        struct dirent *entry;
        char name[256];
        int found = 0;
        while ((entry = readdir(directory)) != 0) {
            if (strcmp(entry->d_name, ".") == 0 || strcmp(entry->d_name, "..") == 0) {
                continue;
            }
            size_t name_length = strlen(entry->d_name);
            if (name_length == 0 || name_length >= sizeof(name)) {
                closedir(directory);
                return -1;
            }
            for (size_t index = 0; index <= name_length; index++) {
                name[index] = entry->d_name[index];
            }
            found = 1;
            break;
        }
        closedir(directory);
        if (!found) {
            break;
        }
        char child[512];
        size_t path_length = strlen(path);
        size_t name_length = strlen(name);
        if (path_length + name_length + 2 >= sizeof(child)) {
            return -1;
        }
        for (size_t index = 0; index < path_length; index++) {
            child[index] = path[index];
        }
        child[path_length] = '/';
        for (size_t index = 0; index < name_length; index++) {
            child[path_length + 1 + index] = name[index];
        }
        child[path_length + 1 + name_length] = 0;
        if (remove_tree(child) != 0) {
            return -1;
        }
    }
    return rmdir(path);
}

static int utility_rm(int argc, char **argv) {
    if (argc >= 4 && strcmp(argv[2], "-r") == 0) {
        if (remove_tree(argv[3]) != 0) {
            print_text("capax-u: rm failed\n");
            return 1;
        }
        return 0;
    }
    if (argc < 3 || unlink(argv[2]) != 0) {
        print_text("capax-u: rm failed\n");
        return 1;
    }
    return 0;
}

static int utility_mv(int argc, char **argv) {
    if (argc < 4 || rename(argv[2], argv[3]) != 0) {
        print_text("capax-u: mv failed\n");
        return 1;
    }
    return 0;
}

static int utility_env(int argc, char **argv) {
    (void)argc;
    (void)argv;
    for (size_t index = 0; environ != 0 && environ[index] != 0; index++) {
        print_text(environ[index]);
        print_text("\n");
    }
    return 0;
}

static int utility_printenv(int argc, char **argv) {
    if (argc < 3) {
        return utility_env(argc, argv);
    }
    int result = 0;
    for (int index = 2; index < argc; index++) {
        const char *value = getenv(argv[index]);
        if (value == 0) {
            result = 1;
            continue;
        }
        print_text(value);
        print_text("\n");
    }
    return result;
}


static int utility_cp(int argc, char **argv) {
    if (argc < 4 || strcmp(argv[2], argv[3]) == 0) {
        print_text("capax-u: cp failed\n");
        return 1;
    }
    int source = open(argv[2], O_RDONLY);
    if (source < 0) {
        print_text("capax-u: cp failed\n");
        return 1;
    }
    int destination = open(argv[3], O_WRONLY | O_CREAT | O_TRUNC);
    if (destination < 0) {
        close(source);
        print_text("capax-u: cp failed\n");
        return 1;
    }
    char buffer[512];
    int failed = 0;
    for (;;) {
        ssize_t count = read(source, buffer, sizeof(buffer));
        if (count < 0) {
            failed = 1;
            break;
        }
        if (count == 0) {
            break;
        }
        if (write_all(destination, buffer, (size_t)count) != 0) {
            failed = 1;
            break;
        }
    }
    if (close(source) != 0) {
        failed = 1;
    }
    if (close(destination) != 0) {
        failed = 1;
    }
    if (failed) {
        print_text("capax-u: cp failed\n");
        return 1;
    }
    return 0;
}

static int utility_tail(int argc, char **argv) {
    int count = 10;
    int index = 2;
    if (argc > 2 && strcmp(argv[2], "-n") == 0) {
        if (argc < 4 || parse_decimal(argv[3], &count) != 0 || count < 0) {
            print_text("capax-u: tail failed\n");
            return 1;
        }
        index = 4;
    }
    int fd = STDIN_FILENO;
    if (index < argc) {
        fd = open(argv[index], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: tail failed\n");
            return 1;
        }
    }
    char *data = 0;
    size_t length = 0;
    size_t capacity = 0;
    int failed = 0;
    for (;;) {
        if (length == capacity) {
            size_t next = capacity == 0 ? 512 : capacity * 2;
            char *bigger = realloc(data, next);
            if (bigger == 0) {
                failed = 1;
                break;
            }
            data = bigger;
            capacity = next;
        }
        ssize_t received = read(fd, data + length, capacity - length);
        if (received < 0) {
            failed = 1;
            break;
        }
        if (received == 0) {
            break;
        }
        length += (size_t)received;
    }
    if (index < argc && close(fd) != 0) {
        failed = 1;
    }
    if (failed) {
        free(data);
        print_text("capax-u: tail failed\n");
        return 1;
    }
    size_t start = 0;
    if (count > 0 && length > 0) {
        size_t position = length;
        if (data[position - 1] == '\n') {
            position--;
        }
        size_t lines = 0;
        while (position > 0) {
            position--;
            if (data[position] == '\n') {
                lines++;
                if (lines >= (size_t)count) {
                    start = position + 1;
                    break;
                }
            }
        }
    }
    int result = 0;
    if (count > 0 && length > start && write_all(1, data + start, length - start) != 0) {
        result = 1;
    }
    free(data);
    return result;
}

static int utility_seq(int argc, char **argv) {
    int first = 1;
    int last = 0;
    if (argc == 3) {
        if (parse_decimal(argv[2], &last) != 0) {
            print_text("capax-u: seq failed\n");
            return 1;
        }
    } else if (argc == 4) {
        if (parse_decimal(argv[2], &first) != 0 || parse_decimal(argv[3], &last) != 0) {
            print_text("capax-u: seq failed\n");
            return 1;
        }
    } else {
        print_text("capax-u: seq failed\n");
        return 1;
    }
    if (first <= last) {
        for (int value = first;; value++) {
            char line[32];
            int length = 0;
            length = append_decimal(line, length, (int)sizeof(line), (unsigned long)value);
            line[length++] = '\n';
            if (write_all(1, line, (size_t)length) != 0) {
                return 1;
            }
            if (value == last) {
                break;
            }
        }
    }
    return 0;
}

static int utility_sleep(int argc, char **argv) {
    int seconds = 0;
    if (argc < 3 || parse_decimal(argv[2], &seconds) != 0) {
        print_text("capax-u: sleep failed\n");
        return 1;
    }
    (void)sleep((unsigned int)seconds);
    return 0;
}

static int utility_basename(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: basename failed\n");
        return 1;
    }
    const char *path = argv[2];
    size_t length = strlen(path);
    while (length > 1 && path[length - 1] == '/') {
        length--;
    }
    if (length == 1 && path[0] == '/') {
        print_text("/\n");
        return 0;
    }
    if (length == 0) {
        print_text(".\n");
        return 0;
    }
    size_t start = length;
    while (start > 0 && path[start - 1] != '/') {
        start--;
    }
    if (write_all(1, path + start, length - start) != 0 || write_all(1, "\n", 1) != 0) {
        return 1;
    }
    return 0;
}

static int utility_dirname(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: dirname failed\n");
        return 1;
    }
    const char *path = argv[2];
    size_t length = strlen(path);
    while (length > 1 && path[length - 1] == '/') {
        length--;
    }
    size_t split = length;
    while (split > 0 && path[split - 1] != '/') {
        split--;
    }
    if (split == 0) {
        print_text(".\n");
        return 0;
    }
    size_t parent_length = split - 1;
    while (parent_length > 0 && path[parent_length - 1] == '/') {
        parent_length--;
    }
    if (parent_length == 0) {
        print_text("/\n");
        return 0;
    }
    if (write_all(1, path, parent_length) != 0 || write_all(1, "\n", 1) != 0) {
        return 1;
    }
    return 0;
}


static int utility_test(int argc, char **argv) {
    int first = 2;
    int last = argc;
    if (strcmp(argv[1], "[") == 0) {
        if (argc < 4 || strcmp(argv[argc - 1], "]") != 0) {
            print_text("capax-u: test failed\n");
            return 2;
        }
        last = argc - 1;
    }
    int negate = 0;
    if (first < last && strcmp(argv[first], "!") == 0) {
        negate = 1;
        first++;
    }
    int count = last - first;
    int result = 2;
    if (count == 0) {
        result = 1;
    } else if (count == 1) {
        result = argv[first][0] != 0 ? 0 : 1;
    } else if (count == 2) {
        const char *operation = argv[first];
        const char *value = argv[first + 1];
        struct stat info;
        if (strcmp(operation, "-e") == 0 || strcmp(operation, "-r") == 0 ||
            strcmp(operation, "-w") == 0) {
            result = stat(value, &info) == 0 ? 0 : 1;
        } else if (strcmp(operation, "-f") == 0) {
            result = stat(value, &info) == 0 && (info.st_mode & S_IFMT) == S_IFREG ? 0 : 1;
        } else if (strcmp(operation, "-d") == 0) {
            result = stat(value, &info) == 0 && (info.st_mode & S_IFMT) == S_IFDIR ? 0 : 1;
        } else if (strcmp(operation, "-z") == 0) {
            result = value[0] == 0 ? 0 : 1;
        } else if (strcmp(operation, "-n") == 0) {
            result = value[0] != 0 ? 0 : 1;
        }
    } else if (count == 3) {
        const char *left = argv[first];
        const char *operation = argv[first + 1];
        const char *right = argv[first + 2];
        int left_number = 0;
        int right_number = 0;
        if (strcmp(operation, "=") == 0) {
            result = strcmp(left, right) == 0 ? 0 : 1;
        } else if (strcmp(operation, "!=") == 0) {
            result = strcmp(left, right) != 0 ? 0 : 1;
        } else if (parse_decimal(left, &left_number) == 0 &&
                   parse_decimal(right, &right_number) == 0) {
            if (strcmp(operation, "-eq") == 0) {
                result = left_number == right_number ? 0 : 1;
            } else if (strcmp(operation, "-ne") == 0) {
                result = left_number != right_number ? 0 : 1;
            } else if (strcmp(operation, "-lt") == 0) {
                result = left_number < right_number ? 0 : 1;
            } else if (strcmp(operation, "-le") == 0) {
                result = left_number <= right_number ? 0 : 1;
            } else if (strcmp(operation, "-gt") == 0) {
                result = left_number > right_number ? 0 : 1;
            } else if (strcmp(operation, "-ge") == 0) {
                result = left_number >= right_number ? 0 : 1;
            }
        }
    }
    if (result == 2) {
        print_text("capax-u: test failed\n");
        return 2;
    }
    if (negate) {
        result = result == 0 ? 1 : 0;
    }
    return result;
}


static int utility_sort(int argc, char **argv) {
    int reverse = 0;
    int index = 2;
    if (argc > 2 && strcmp(argv[2], "-r") == 0) {
        reverse = 1;
        index = 3;
    }
    int fd = STDIN_FILENO;
    if (index < argc) {
        fd = open(argv[index], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: sort failed\n");
            return 1;
        }
    }
    char *data = 0;
    size_t length = 0;
    size_t capacity = 0;
    int failed = 0;
    for (;;) {
        if (length == capacity) {
            size_t next = capacity == 0 ? 512 : capacity * 2;
            char *bigger = realloc(data, next);
            if (bigger == 0) {
                failed = 1;
                break;
            }
            data = bigger;
            capacity = next;
        }
        ssize_t got = read(fd, data + length, capacity - length);
        if (got < 0) {
            failed = 1;
            break;
        }
        if (got == 0) {
            break;
        }
        length += (size_t)got;
    }
    if (index < argc && close(fd) != 0) {
        failed = 1;
    }
    if (failed) {
        free(data);
        print_text("capax-u: sort failed\n");
        return 1;
    }
    if (length == capacity) {
        char *bigger = realloc(data, length + 1);
        if (bigger == 0) {
            free(data);
            print_text("capax-u: sort failed\n");
            return 1;
        }
        data = bigger;
        capacity = length + 1;
    }
    data[length] = 0;
    char **lines = 0;
    size_t count = 0;
    size_t line_capacity = 0;
    size_t position = 0;
    while (position < length) {
        size_t start = position;
        while (position < length && data[position] != '\n') {
            position++;
        }
        if (position < length && data[position] == '\n') {
            data[position] = 0;
            position++;
        }
        if (count == line_capacity) {
            size_t next = line_capacity == 0 ? 16 : line_capacity * 2;
            char **bigger = realloc(lines, next * sizeof(char *));
            if (bigger == 0) {
                free(lines);
                free(data);
                print_text("capax-u: sort failed\n");
                return 1;
            }
            lines = bigger;
            line_capacity = next;
        }
        lines[count++] = data + start;
    }
    for (size_t i = 1; i < count; i++) {
        char *key = lines[i];
        size_t j = i;
        while (j > 0) {
            int order = strcmp(lines[j - 1], key);
            if (reverse) {
                order = -order;
            }
            if (order <= 0) {
                break;
            }
            lines[j] = lines[j - 1];
            j--;
        }
        lines[j] = key;
    }
    int result = 0;
    for (size_t i = 0; i < count; i++) {
        size_t line_length = strlen(lines[i]);
        if (write_all(1, lines[i], line_length) != 0 ||
            write_all(1, "\n", 1) != 0) {
            result = 1;
            break;
        }
    }
    free(lines);
    free(data);
    return result;
}

static int utility_uname(int argc, char **argv) {
    const char *system_name = "Capax";
    const char *node_name = "capax";
    const char *release = "0.1";
    const char *version = "1";
    const char *machine = "arm64";
    char line[160];
    int length = 0;
    if (argc == 2) {
        length = append_text(line, length, (int)sizeof(line), system_name);
    } else if (argc == 3 && strcmp(argv[2], "-a") == 0) {
        length = append_text(line, length, (int)sizeof(line), system_name);
        length = append_text(line, length, (int)sizeof(line), " ");
        length = append_text(line, length, (int)sizeof(line), node_name);
        length = append_text(line, length, (int)sizeof(line), " ");
        length = append_text(line, length, (int)sizeof(line), release);
        length = append_text(line, length, (int)sizeof(line), " ");
        length = append_text(line, length, (int)sizeof(line), version);
        length = append_text(line, length, (int)sizeof(line), " ");
        length = append_text(line, length, (int)sizeof(line), machine);
    } else if (argc == 3 &&
               (strcmp(argv[2], "-s") == 0 || strcmp(argv[2], "-n") == 0 ||
                strcmp(argv[2], "-r") == 0 || strcmp(argv[2], "-v") == 0 ||
                strcmp(argv[2], "-m") == 0)) {
        const char *value = system_name;
        if (strcmp(argv[2], "-n") == 0) {
            value = node_name;
        } else if (strcmp(argv[2], "-r") == 0) {
            value = release;
        } else if (strcmp(argv[2], "-v") == 0) {
            value = version;
        } else if (strcmp(argv[2], "-m") == 0) {
            value = machine;
        }
        length = append_text(line, length, (int)sizeof(line), value);
    } else {
        print_text("capax-u: uname failed\n");
        return 1;
    }
    length = append_text(line, length, (int)sizeof(line), "\n");
    return write_all(1, line, (size_t)length) == 0 ? 0 : 1;
}

static int tr_read_character(const char **text, unsigned char *value) {
    const char *cursor = *text;
    if (*cursor == 0) {
        return -1;
    }
    if (*cursor != '\\') {
        *value = (unsigned char)*cursor++;
        *text = cursor;
        return 0;
    }
    cursor++;
    if (*cursor == 0) {
        return -1;
    }
    char character = *cursor++;
    switch (character) {
        case 'a':
            *value = 7;
            break;
        case 'b':
            *value = 8;
            break;
        case 'f':
            *value = 12;
            break;
        case 'n':
            *value = 10;
            break;
        case 'r':
            *value = 13;
            break;
        case 't':
            *value = 9;
            break;
        case 'v':
            *value = 11;
            break;
        case '\\':
            *value = '\\';
            break;
        case 'x': {
            int digits = 0;
            unsigned int number = 0;
            while (digits < 2) {
                int digit = -1;
                if (*cursor >= '0' && *cursor <= '9') {
                    digit = *cursor - '0';
                } else if (*cursor >= 'a' && *cursor <= 'f') {
                    digit = *cursor - 'a' + 10;
                } else if (*cursor >= 'A' && *cursor <= 'F') {
                    digit = *cursor - 'A' + 10;
                }
                if (digit < 0) {
                    break;
                }
                number = number * 16 + (unsigned int)digit;
                cursor++;
                digits++;
            }
            if (digits == 0) {
                return -1;
            }
            *value = (unsigned char)number;
            break;
        }
        default:
            if (character >= '0' && character <= '7') {
                unsigned int number = (unsigned int)(character - '0');
                int more = 2;
                while (more > 0 && *cursor >= '0' && *cursor <= '7') {
                    number = number * 8 + (unsigned int)(*cursor - '0');
                    cursor++;
                    more--;
                }
                *value = (unsigned char)number;
            } else {
                *value = (unsigned char)character;
            }
            break;
    }
    *text = cursor;
    return 0;
}

static int tr_parse_set(const char *text, unsigned char *set, int capacity,
                        int *count) {
    const char *cursor = text;
    int used = 0;
    while (*cursor != 0) {
        unsigned char first = 0;
        if (tr_read_character(&cursor, &first) != 0) {
            return -1;
        }
        if (*cursor == '-' && cursor[1] != 0) {
            cursor++;
            unsigned char last = 0;
            if (tr_read_character(&cursor, &last) != 0 || first > last) {
                return -1;
            }
            for (int value = first; value <= last; value++) {
                if (used + 1 >= capacity) {
                    return -1;
                }
                set[used++] = (unsigned char)value;
            }
        } else {
            if (used + 1 >= capacity) {
                return -1;
            }
            set[used++] = first;
        }
    }
    *count = used;
    return 0;
}

static int utility_tr(int argc, char **argv) {
    int delete_mode = 0;
    int squeeze_mode = 0;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        for (size_t letter = 1; argv[index][letter] != 0; letter++) {
            if (argv[index][letter] == 'd') {
                delete_mode = 1;
            } else if (argv[index][letter] == 's') {
                squeeze_mode = 1;
            } else {
                print_text("capax-u: tr failed\n");
                return 1;
            }
        }
        index++;
    }
    const char *sets[2] = {0, 0};
    int set_count = 0;
    while (index < argc) {
        if (set_count >= 2) {
            print_text("capax-u: tr failed\n");
            return 1;
        }
        sets[set_count++] = argv[index++];
    }
    if (set_count < 1 ||
        (set_count == 1 && !delete_mode && !squeeze_mode) ||
        (delete_mode && set_count == 2 && !squeeze_mode)) {
        print_text("capax-u: tr failed\n");
        return 1;
    }
    unsigned char first[512];
    unsigned char second[512];
    int first_count = 0;
    int second_count = 0;
    if (tr_parse_set(sets[0], first, (int)sizeof(first), &first_count) != 0 ||
        (set_count == 2 &&
         tr_parse_set(sets[1], second, (int)sizeof(second), &second_count) != 0)) {
        print_text("capax-u: tr failed\n");
        return 1;
    }
    int translate = !delete_mode && set_count == 2;
    if (translate && second_count == 0) {
        print_text("capax-u: tr failed\n");
        return 1;
    }
    unsigned char delete_set[256];
    unsigned char squeeze_set[256];
    unsigned char mapping[256];
    for (int value = 0; value < 256; value++) {
        delete_set[value] = 0;
        squeeze_set[value] = 0;
        mapping[value] = (unsigned char)value;
    }
    for (int value = 0; value < first_count; value++) {
        if (delete_mode) {
            delete_set[first[value]] = 1;
        }
        if (translate) {
            int mapped = value < second_count ? value : second_count - 1;
            mapping[first[value]] = second[mapped];
        }
    }
    if (squeeze_mode) {
        if (set_count == 2) {
            for (int value = 0; value < second_count; value++) {
                squeeze_set[second[value]] = 1;
            }
        } else {
            for (int value = 0; value < first_count; value++) {
                squeeze_set[first[value]] = 1;
            }
        }
    }
    unsigned char input[256];
    unsigned char output[256];
    size_t output_length = 0;
    int have_last = 0;
    unsigned char last = 0;
    for (;;) {
        ssize_t count = read(STDIN_FILENO, input, sizeof(input));
        if (count < 0) {
            print_text("capax-u: tr failed\n");
            return 1;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t cursor = 0; cursor < count; cursor++) {
            unsigned char byte = input[cursor];
            if (delete_mode && delete_set[byte]) {
                continue;
            }
            if (translate) {
                byte = mapping[byte];
            }
            if (squeeze_mode && squeeze_set[byte] && have_last && byte == last) {
                continue;
            }
            output[output_length++] = byte;
            last = byte;
            have_last = 1;
            if (output_length == sizeof(output)) {
                if (write_all(STDOUT_FILENO, (const char *)output,
                              output_length) != 0) {
                    print_text("capax-u: tr failed\n");
                    return 1;
                }
                output_length = 0;
            }
        }
    }
    if (output_length != 0 &&
        write_all(STDOUT_FILENO, (const char *)output, output_length) != 0) {
        print_text("capax-u: tr failed\n");
        return 1;
    }
    return 0;
}

#define PRINTF_LEFT 1
#define PRINTF_PLUS 2
#define PRINTF_SPACE 4
#define PRINTF_ALT 8
#define PRINTF_ZERO 16

static char printf_output[1024];
static size_t printf_output_length;

static int printf_flush(void) {
    if (printf_output_length == 0) {
        return 1;
    }
    int ok = write_all(1, printf_output, printf_output_length) == 0;
    printf_output_length = 0;
    return ok;
}

static int printf_write(const char *text, size_t length) {
    while (length > 0) {
        size_t space = sizeof(printf_output) - printf_output_length;
        if (space == 0) {
            if (!printf_flush()) {
                return 0;
            }
            space = sizeof(printf_output);
        }
        size_t chunk = length < space ? length : space;
        for (size_t index = 0; index < chunk; index++) {
            printf_output[printf_output_length++] = text[index];
        }
        text += chunk;
        length -= chunk;
    }
    return 1;
}

static int printf_pad(char character, int count) {
    char buffer[32];
    for (int index = 0; index < (int)sizeof(buffer); index++) {
        buffer[index] = character;
    }
    while (count > 0) {
        int chunk = count > (int)sizeof(buffer) ? (int)sizeof(buffer) : count;
        if (!printf_write(buffer, (size_t)chunk)) {
            return 0;
        }
        count -= chunk;
    }
    return 1;
}

static int printf_output_string(const char *text, size_t length, int flags,
                                int width, int precision) {
    if (precision >= 0 && length > (size_t)precision) {
        length = (size_t)precision;
    }
    int padding = width > (int)length ? width - (int)length : 0;
    if (!(flags & PRINTF_LEFT) && !printf_pad(' ', padding)) {
        return 0;
    }
    if (!printf_write(text, length)) {
        return 0;
    }
    if ((flags & PRINTF_LEFT) && !printf_pad(' ', padding)) {
        return 0;
    }
    return 1;
}

static int printf_output_number(unsigned long value, int negative, int base,
                                int uppercase, int flags, int width, int precision,
                                int signed_conversion, int alternate) {
    char digits[80];
    int position = (int)sizeof(digits);
    int zero = value == 0;
    if (precision == 0 && zero) {
        position = (int)sizeof(digits);
    } else {
        unsigned long remaining = value;
        do {
            int digit = (int)(remaining % (unsigned long)base);
            digits[--position] = (char)(digit < 10 ? '0' + digit
                                                   : (uppercase ? 'A' : 'a') + digit - 10);
            remaining /= (unsigned long)base;
        } while (remaining != 0);
    }
    int count = (int)sizeof(digits) - position;
    int precision_zeros = precision > count ? precision - count : 0;
    char prefix[4];
    int prefix_length = 0;
    if (signed_conversion) {
        if (negative) {
            prefix[prefix_length++] = '-';
        } else if (flags & PRINTF_PLUS) {
            prefix[prefix_length++] = '+';
        } else if (flags & PRINTF_SPACE) {
            prefix[prefix_length++] = ' ';
        }
    }
    if (alternate && base == 16 && !zero) {
        prefix[prefix_length++] = '0';
        prefix[prefix_length++] = uppercase ? 'X' : 'x';
    }
    if (alternate && base == 8 && precision_zeros == 0 &&
        (count == 0 || digits[position] != '0')) {
        prefix[prefix_length++] = '0';
    }
    int total = prefix_length + precision_zeros + count;
    int padding = width > total ? width - total : 0;
    int zero_padding = (flags & PRINTF_ZERO) && !(flags & PRINTF_LEFT) &&
                       precision < 0;
    if (!(flags & PRINTF_LEFT) && !zero_padding && !printf_pad(' ', padding)) {
        return 0;
    }
    if (prefix_length != 0 && !printf_write(prefix, (size_t)prefix_length)) {
        return 0;
    }
    if (!(flags & PRINTF_LEFT) && zero_padding && !printf_pad('0', padding)) {
        return 0;
    }
    if (precision_zeros != 0 && !printf_pad('0', precision_zeros)) {
        return 0;
    }
    if (count != 0 && !printf_write(digits + position, (size_t)count)) {
        return 0;
    }
    if ((flags & PRINTF_LEFT) && !printf_pad(' ', padding)) {
        return 0;
    }
    return 1;
}

static int printf_escape(const char *text, size_t *index, char *bytes,
                         size_t *byte_count, int *stop) {
    size_t position = *index + 1;
    char character = text[position];
    if (character == 0) {
        bytes[(*byte_count)++] = '\\';
        *index = position;
        return 1;
    }
    position++;
    char result = character;
    int have_result = 1;
    if (character >= '0' && character <= '7') {
        int value = character - '0';
        int remaining = character == '0' ? 3 : 2;
        while (remaining > 0 && text[position] >= '0' && text[position] <= '7') {
            value = value * 8 + (text[position] - '0');
            position++;
            remaining--;
        }
        result = (char)value;
    } else if (character == 'x') {
        int value = 0;
        int digits = 0;
        while (digits < 2) {
            char digit = text[position];
            int number = -1;
            if (digit >= '0' && digit <= '9') {
                number = digit - '0';
            } else if (digit >= 'a' && digit <= 'f') {
                number = digit - 'a' + 10;
            } else if (digit >= 'A' && digit <= 'F') {
                number = digit - 'A' + 10;
            }
            if (number < 0) {
                break;
            }
            value = value * 16 + number;
            position++;
            digits++;
        }
        if (digits == 0) {
            result = 'x';
        } else {
            result = (char)value;
        }
    } else if (character == 'a') {
        result = '\a';
    } else if (character == 'b') {
        result = '\b';
    } else if (character == 'f') {
        result = '\f';
    } else if (character == 'n') {
        result = '\n';
    } else if (character == 'r') {
        result = '\r';
    } else if (character == 't') {
        result = '\t';
    } else if (character == 'v') {
        result = '\v';
    } else if (character == '\\') {
        result = '\\';
    } else if (character == 'c') {
        *stop = 1;
        have_result = 0;
    }
    if (have_result) {
        bytes[(*byte_count)++] = result;
    }
    *index = position;
    return 1;
}

static int printf_parse_number(const char *text, unsigned long *value,
                               int *negative) {
    const char *cursor = text;
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    *negative = 0;
    if (*cursor == '-') {
        *negative = 1;
        cursor++;
    } else if (*cursor == '+') {
        cursor++;
    }
    if (*cursor == '\'' || *cursor == '"') {
        if (cursor[1] == 0) {
            return 0;
        }
        *value = (unsigned char)cursor[1];
        return 1;
    }
    int base = 10;
    if (cursor[0] == '0' && (cursor[1] == 'x' || cursor[1] == 'X')) {
        base = 16;
        cursor += 2;
    } else if (cursor[0] == '0' && cursor[1] >= '0' && cursor[1] <= '7') {
        base = 8;
        cursor++;
    } else if (cursor[0] == '0' && cursor[1] == 0) {
        *value = 0;
        *negative = 0;
        return 1;
    }
    unsigned long result = 0;
    int digits = 0;
    while (*cursor != 0) {
        int digit = -1;
        if (*cursor >= '0' && *cursor <= '9') {
            digit = *cursor - '0';
        } else if (*cursor >= 'a' && *cursor <= 'f') {
            digit = *cursor - 'a' + 10;
        } else if (*cursor >= 'A' && *cursor <= 'F') {
            digit = *cursor - 'A' + 10;
        }
        if (digit < 0 || digit >= base) {
            break;
        }
        result = result * (unsigned long)base + (unsigned long)digit;
        digits++;
        cursor++;
    }
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (digits == 0 || *cursor != 0) {
        return 0;
    }
    *value = result;
    return 1;
}

static int printf_format(const char *format, int *argument_index, int argc,
                         char **argv, int *used_argument, int *stop) {
    const char *cursor = format;
    while (*cursor != 0 && !*stop) {
        if (*cursor == '\\') {
            size_t index = (size_t)(cursor - format);
            char bytes[2];
            size_t byte_count = 0;
            printf_escape(format, &index, bytes, &byte_count, stop);
            if (byte_count != 0 && !printf_write(bytes, byte_count)) {
                return 0;
            }
            cursor = format + index;
            continue;
        }
        if (*cursor != '%') {
            if (!printf_write(cursor, 1)) {
                return 0;
            }
            cursor++;
            continue;
        }
        cursor++;
        if (*cursor == '%') {
            if (!printf_write("%", 1)) {
                return 0;
            }
            cursor++;
            continue;
        }
        int flags = 0;
        while (*cursor == '-' || *cursor == '+' || *cursor == ' ' ||
               *cursor == '#' || *cursor == '0') {
            if (*cursor == '-') {
                flags |= PRINTF_LEFT;
            } else if (*cursor == '+') {
                flags |= PRINTF_PLUS;
            } else if (*cursor == ' ') {
                flags |= PRINTF_SPACE;
            } else if (*cursor == '#') {
                flags |= PRINTF_ALT;
            } else {
                flags |= PRINTF_ZERO;
            }
            cursor++;
        }
        int width = 0;
        while (*cursor >= '0' && *cursor <= '9') {
            width = width * 10 + (*cursor - '0');
            cursor++;
        }
        int precision = -1;
        if (*cursor == '.') {
            cursor++;
            precision = 0;
            while (*cursor >= '0' && *cursor <= '9') {
                precision = precision * 10 + (*cursor - '0');
                cursor++;
            }
        }
        while (*cursor == 'l' || *cursor == 'h' || *cursor == 'z' ||
               *cursor == 'j' || *cursor == 't' || *cursor == 'L') {
            cursor++;
        }
        if (*cursor == 0) {
            return 0;
        }
        char conversion = *cursor++;
        const char *argument = "";
        if (*argument_index < argc) {
            argument = argv[(*argument_index)++];
        } else if (conversion == 'd' || conversion == 'i' || conversion == 'u' ||
                   conversion == 'o' || conversion == 'x' || conversion == 'X') {
            argument = "0";
        }
        if (conversion == 's') {
            if (!printf_output_string(argument, strlen(argument), flags, width,
                                      precision)) {
                return 0;
            }
        } else if (conversion == 'b') {
            char decoded[512];
            size_t decoded_length = 0;
            size_t decode_index = 0;
            while (argument[decode_index] != 0 && !*stop) {
                if (argument[decode_index] == '\\') {
                    char bytes[2];
                    size_t byte_count = 0;
                    size_t escape_index = decode_index;
                    printf_escape(argument, &escape_index, bytes, &byte_count, stop);
                    if (byte_count != 0) {
                        if (decoded_length + 1 >= sizeof(decoded)) {
                            return 0;
                        }
                        decoded[decoded_length++] = bytes[0];
                    }
                    decode_index = escape_index;
                } else {
                    if (decoded_length + 1 >= sizeof(decoded)) {
                        return 0;
                    }
                    decoded[decoded_length++] = argument[decode_index++];
                }
            }
            if (!printf_output_string(decoded, decoded_length, flags, width,
                                      precision)) {
                return 0;
            }
        } else if (conversion == 'c') {
            char character = argument[0];
            if (!printf_output_string(&character, 1, flags, width, precision)) {
                return 0;
            }
        } else if (conversion == 'd' || conversion == 'i' || conversion == 'u' ||
                   conversion == 'o' || conversion == 'x' || conversion == 'X') {
            unsigned long number = 0;
            int negative = 0;
            if (!printf_parse_number(argument, &number, &negative)) {
                print_text("capax-u: printf: invalid number\n");
                return 0;
            }
            int base = 10;
            int signed_conversion = conversion == 'd' || conversion == 'i';
            int uppercase = conversion == 'X';
            if (conversion == 'o') {
                base = 8;
            } else if (conversion == 'x' || conversion == 'X') {
                base = 16;
            }
            unsigned long output_value = number;
            if (!signed_conversion && negative) {
                output_value = (unsigned long)(-(long)number);
            }
            if (!printf_output_number(output_value, negative && signed_conversion,
                                      base, uppercase, flags, width, precision,
                                      signed_conversion, flags & PRINTF_ALT)) {
                return 0;
            }
        } else {
            print_text("capax-u: printf: invalid conversion\n");
            return 0;
        }
        *used_argument = 1;
    }
    return 1;
}

static int utility_printf(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: printf: format required\n");
        return 1;
    }
    int argument_index = 3;
    int ok = 1;
    for (;;) {
        int used_argument = 0;
        int stop = 0;
        if (!printf_format(argv[2], &argument_index, argc, argv, &used_argument,
                           &stop)) {
            ok = 0;
            break;
        }
        if (stop || !used_argument || argument_index >= argc) {
            break;
        }
    }
    if (!printf_flush()) {
        ok = 0;
    }
    return ok ? 0 : 1;
}

#ifdef CAPAX_UTIL_FULL
#include "u_extra.inc"
#endif

int main(int argc, char **argv) {
    if (argc < 2) {
        print_text("capax-u: utility name required\n");
        return 2;
    }
    const char *name = argv[1];
    if (strcmp(name, "echo") == 0) {
        return utility_echo(argc, argv);
    }
    if (strcmp(name, "printf") == 0) {
        return utility_printf(argc, argv);
    }
#ifdef CAPAX_UTIL_FULL
    int full_result = utility_full(name, argc, argv);
    if (full_result == -1) {
        /* Continue to the unknown-utility path. */
    } else {
        return full_result;
    }
#endif
    if (strcmp(name, "tr") == 0) {
        return utility_tr(argc, argv);
    }
    if (strcmp(name, "echoargs") == 0) {
        return utility_echoargs(argc, argv);
    }
    if (strcmp(name, "pwd") == 0) {
        return utility_pwd();
    }
    if (strcmp(name, "ls") == 0) {
        return utility_ls(argc, argv);
    }
    if (strcmp(name, "cat") == 0) {
        return utility_cat(argc, argv);
    }
    if (strcmp(name, "wc") == 0) {
        return utility_wc(argc, argv);
    }
    if (strcmp(name, "head") == 0) {
        return utility_head(argc, argv);
    }
    if (strcmp(name, "grep") == 0) {
        return utility_grep(argc, argv);
    }
    if (strcmp(name, "touch") == 0) {
        return utility_touch(argc, argv);
    }
    if (strcmp(name, "mkdir") == 0) {
        return utility_mkdir(argc, argv);
    }
    if (strcmp(name, "rmdir") == 0) {
        return utility_rmdir(argc, argv);
    }
    if (strcmp(name, "rm") == 0) {
        return utility_rm(argc, argv);
    }
    if (strcmp(name, "mv") == 0) {
        return utility_mv(argc, argv);
    }
    if (strcmp(name, "test") == 0 || strcmp(name, "[") == 0) {
        return utility_test(argc, argv);
    }
    if (strcmp(name, "env") == 0) {
        return utility_env(argc, argv);
    }
    if (strcmp(name, "printenv") == 0) {
        return utility_printenv(argc, argv);
    }
    if (strcmp(name, "cp") == 0) {
        return utility_cp(argc, argv);
    }
    if (strcmp(name, "tail") == 0) {
        return utility_tail(argc, argv);
    }
    if (strcmp(name, "seq") == 0) {
        return utility_seq(argc, argv);
    }
    if (strcmp(name, "sort") == 0) {
        return utility_sort(argc, argv);
    }
    if (strcmp(name, "uname") == 0) {
        return utility_uname(argc, argv);
    }
    if (strcmp(name, "sleep") == 0) {
        return utility_sleep(argc, argv);
    }
    if (strcmp(name, "basename") == 0) {
        return utility_basename(argc, argv);
    }
    if (strcmp(name, "dirname") == 0) {
        return utility_dirname(argc, argv);
    }
    if (strcmp(name, "true") == 0) {
        return 0;
    }
    if (strcmp(name, "false") == 0) {
        return 1;
    }
#ifdef CAPAX_UTIL_FULL
    int file_result = utility_fs_exec(name, argc, argv);
    if (file_result >= 0) {
        return file_result;
    }
#endif
    print_text("capax-u: unknown utility: ");
    print_text(name);
    print_text("\n");
    return 2;
}
