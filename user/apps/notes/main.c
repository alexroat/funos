#include <fcntl.h>
#include <string.h>
#include <unistd.h>

static void say(const char *text) {
    write(1, text, strlen(text));
}

static int display_file(const char *path) {
    int file = open(path, O_RDONLY);
    if (file < 0) {
        say("Notes: cannot open file\n");
        return 1;
    }
    char buffer[256];
    for (;;) {
        ssize_t count = read(file, buffer, sizeof(buffer));
        if (count <= 0) {
            break;
        }
        write(1, buffer, (size_t)count);
    }
    close(file);
    return 0;
}

int main(int argc, char **argv) {
    if (argc > 1) {
        return display_file(argv[1]);
    }
    say("Notes\n");
    say("Note: ");
    char input[256];
    ssize_t count = read(0, input, sizeof(input) - 1);
    if (count <= 0) {
        return 0;
    }
    input[count] = 0;
    while (count > 0 && (input[count - 1] == '\n' || input[count - 1] == '\r')) {
        input[--count] = 0;
    }
    if (count == 0) {
        return 0;
    }
    int file = open("/Users/Shared/Notes.txt", O_WRONLY | O_CREAT | O_APPEND);
    if (file < 0) {
        say("Notes: cannot write /Users/Shared/Notes.txt\n");
        return 1;
    }
    write(file, input, (size_t)count);
    write(file, "\n", 1);
    close(file);
    say("Saved to /Users/Shared/Notes.txt\n");
    return 0;
}
