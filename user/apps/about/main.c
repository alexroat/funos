#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void say(const char *text) {
    write(1, text, strlen(text));
}

int main(void) {
    say("Capax About\n");
    say("System: Capax 0.1\n");
    say("Kernel: microkernel (threads, address spaces, IPC, timers)\n");
    say("Userland: POSIX services, shell, Capax Apps\n");
    say("Architecture: arm64\n");
    const char *application = getenv("CAPAX_APP");
    const char *name = getenv("CAPAX_APP_NAME");
    if (name != 0 && name[0] != 0) {
        say("Application: ");
        say(name);
        say("\n");
    }
    if (application != 0 && application[0] != 0) {
        say("Bundle: ");
        say(application);
        say("\n");
    }
    return 0;
}
