#include <unistd.h>
#include <signal.h>
#include <string.h>

int main(int argc, char **argv) {
    const char message[] = "capax-hello: hello from C\n";
    write(1, message, sizeof(message) - 1);
    if (argc > 1 && argv[1] != 0 && strcmp(argv[1], "sig") == 0) {
        raise(SIGUSR1);
    }
    return 0;
}
