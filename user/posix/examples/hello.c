#include <unistd.h>

int main(void) {
    const char message[] = "funos-hello: hello from C\n";
    write(1, message, sizeof(message) - 1);
    return 0;
}
