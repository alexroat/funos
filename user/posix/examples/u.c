#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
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
    char line[256];
    int length = 0;
    for (int i = 2; i < argc; i++) {
        if (i > 2) {
            length = append_text(line, length, (int)sizeof(line), " ");
        }
        length = append_text(line, length, (int)sizeof(line), argv[i]);
    }
    length = append_text(line, length, (int)sizeof(line), "\n");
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

static int utility_cat(int argc, char **argv) {
    int fd;
    if (argc < 3) {
        fd = STDIN_FILENO;
    } else {
        fd = open(argv[2], O_RDONLY);
        if (fd < 0) {
            print_text("capax-u: cat failed\n");
            return 1;
        }
    }
    char buffer[64];
    for (;;) {
        ssize_t length = read(fd, buffer, sizeof(buffer));
        if (length < 0) {
            if (fd != STDIN_FILENO) {
                close(fd);
            }
            print_text("capax-u: cat failed\n");
            return 1;
        }
        if (length == 0) {
            break;
        }
        write(1, buffer, (size_t)length);
    }
    if (fd != STDIN_FILENO) {
        close(fd);
    }
    return 0;
}

static int utility_wc(int argc, char **argv) {
    int fd = STDIN_FILENO;
    if (argc > 2) {
        fd = open(argv[2], O_RDONLY);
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
            close(fd);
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
    length = append_decimal(line, length, (int)sizeof(line), lines);
    length = append_text(line, length, (int)sizeof(line), " ");
    length = append_decimal(line, length, (int)sizeof(line), words);
    length = append_text(line, length, (int)sizeof(line), " ");
    length = append_decimal(line, length, (int)sizeof(line), bytes);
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

static int utility_mkdir(int argc, char **argv) {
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

static int utility_rm(int argc, char **argv) {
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

static int utility_printenv(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: printenv NAME\n");
        return 2;
    }
    const char *value = getenv(argv[2]);
    if (value == 0) {
        return 1;
    }
    print_text(value);
    print_text("\n");
    return 0;
}

int main(int argc, char **argv) {
    if (argc < 2) {
        print_text("capax-u: utility name required\n");
        return 2;
    }
    const char *name = argv[1];
    if (strcmp(name, "echo") == 0) {
        return utility_echo(argc, argv);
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
    if (strcmp(name, "printenv") == 0) {
        return utility_printenv(argc, argv);
    }
    if (strcmp(name, "true") == 0) {
        return 0;
    }
    if (strcmp(name, "false") == 0) {
        return 1;
    }
    print_text("capax-u: unknown utility: ");
    print_text(name);
    print_text("\n");
    return 2;
}
