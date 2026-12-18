#include <unistd.h>

int main(void) {
    const char prompt[] = "capax-stdin: ready\n";
    const char prefix[] = "capax-stdin: got: ";
    const char error[] = "capax-stdin: read failed\n";
    char line[64];
    write(1, prompt, sizeof(prompt) - 1);
    ssize_t length = read(0, line, sizeof(line));
    if (length < 0) {
        write(2, error, sizeof(error) - 1);
        return 1;
    }
    write(1, prefix, sizeof(prefix) - 1);
    write(1, line, (size_t)length);
    return 0;
}
