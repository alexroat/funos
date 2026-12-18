#include <dirent.h>
#include <fcntl.h>
#include <funos.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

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
    print_text("funos-sh: ");
    print_text(command);
    print_text(": failed\n");
}

static int run_builtin(const char *name, const char *arguments) {
    if (strcmp(name, "echo") == 0) {
        print_text(arguments);
        print_text("\n");
        return 0;
    }
    if (strcmp(name, "pwd") == 0) {
        char cwd[64];
        if (getcwd(cwd, sizeof(cwd)) == 0) {
            command_error("pwd");
            return 1;
        }
        print_text(cwd);
        print_text("\n");
        return 0;
    }
    if (strcmp(name, "cd") == 0) {
        if (arguments[0] == 0 || chdir(arguments) != 0) {
            command_error("cd");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "mkdir") == 0) {
        if (arguments[0] == 0 || mkdir(arguments, 0755) != 0) {
            command_error("mkdir");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "rmdir") == 0) {
        if (arguments[0] == 0 || rmdir(arguments) != 0) {
            command_error("rmdir");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "rm") == 0) {
        if (arguments[0] == 0 || unlink(arguments) != 0) {
            command_error("rm");
            return 1;
        }
        return 0;
    }
    if (strcmp(name, "cat") == 0) {
        if (arguments[0] == 0) {
            command_error("cat");
            return 1;
        }
        int fd = open(arguments, O_RDONLY);
        if (fd < 0) {
            command_error("cat");
            return 1;
        }
        char buffer[64];
        for (;;) {
            ssize_t length = read(fd, buffer, sizeof(buffer));
            if (length < 0) {
                close(fd);
                command_error("cat");
                return 1;
            }
            if (length == 0) {
                break;
            }
            write(1, buffer, (size_t)length);
        }
        close(fd);
        return 0;
    }
    if (strcmp(name, "ls") == 0) {
        const char *path = arguments[0] == 0 ? "." : arguments;
        DIR *directory = opendir(path);
        if (directory == 0) {
            command_error("ls");
            return 1;
        }
        struct dirent *entry;
        while ((entry = readdir(directory)) != 0) {
            print_text(entry->d_name);
            print_text("\n");
        }
        closedir(directory);
        return 0;
    }
    if (strcmp(name, "run") == 0) {
        if (arguments[0] == 0 || strlen(arguments) > 16) {
            command_error("run");
            return 1;
        }
        long handle = funos_spawn(arguments, FUNOS_CAP_OUTPUT, FUNOS_CAP_INPUT,
                                  FUNOS_CAP_POSIX_REQUEST, FUNOS_CAP_POSIX_REPLY);
        if (handle < 0) {
            command_error("run");
            return 1;
        }
        long status = funos_wait(handle);
        funos_release(handle);
        print_text("funos-sh: exit ");
        print_decimal(status);
        print_text("\n");
        return status == 0 ? 0 : 1;
    }
    if (strcmp(name, "exit") == 0) {
        return 0;
    }
    command_error(name);
    return 1;
}

static int shell_exit(const char *name) {
    return strcmp(name, "exit") == 0;
}

int main(void) {
    const char help[] =
        "funos-sh builtins: help echo pwd cd ls cat mkdir rmdir rm run exit\n";
    print_text("funos-sh: ready\n");
    char line[128];
    for (;;) {
        print_text("funos-sh> ");
        ssize_t length = read(0, line, sizeof(line) - 1);
        if (length <= 0) {
            return 1;
        }
        while (length > 0 && (line[length - 1] == '\n' || line[length - 1] == '\r')) {
            length--;
        }
        line[length] = 0;
        char *command = line;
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
        run_builtin(command, arguments);
    }
}
