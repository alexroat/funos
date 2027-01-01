#include <string.h>
#include <unistd.h>

static void say(const char *text) {
    write(1, text, strlen(text));
}

int main(int argc, char **argv) {
    say("capax-fs-exec: hello\n");
    if (argc > 1) {
        say("capax-fs-exec: arg=");
        say(argv[1]);
        say("\n");
    }
    if (argc > 2) {
        return 7;
    }
    return 0;
}
