#include <string.h>
#include <unistd.h>

static int append_text(char *buffer, int length, const char *text) {
    while (*text != 0) {
        buffer[length++] = *text++;
    }
    return length;
}

static int append_decimal(char *buffer, int length, unsigned long value) {
    char digits[24];
    int count = 0;
    do {
        digits[count++] = (char)('0' + (value % 10));
        value /= 10;
    } while (value != 0);
    while (count > 0) {
        buffer[length++] = digits[--count];
    }
    return length;
}

int main(int argc, char **argv) {
    char line[128];
    int length = 0;
    length = append_text(line, length, "funos-args: ");
    length = append_decimal(line, length, (unsigned long)argc);
    for (int i = 0; i < argc; i++) {
        length = append_text(line, length, " ");
        length = append_text(line, length, argv[i]);
    }
    length = append_text(line, length, "\n");
    write(1, line, (size_t)length);
    return 0;
}
