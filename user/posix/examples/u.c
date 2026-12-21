#include <dirent.h>
#include <fcntl.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static void print_text(const char *text) {
    write(1, text, strlen(text));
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
    if (strcmp(name, "mkdir") == 0) {
        return utility_mkdir(argc, argv);
    }
    if (strcmp(name, "rmdir") == 0) {
        return utility_rmdir(argc, argv);
    }
    if (strcmp(name, "rm") == 0) {
        return utility_rm(argc, argv);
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
