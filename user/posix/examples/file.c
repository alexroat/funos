#include <fcntl.h>
#include <unistd.h>

int main(void) {
    const char path[] = "cfile";
    const char contents[] = "funos-cfile: written from C\n";
    const char open_error[] = "funos-cfile: open failed\n";
    const char write_error[] = "funos-cfile: write failed\n";
    const char read_error[] = "funos-cfile: read failed\n";
    const char prefix[] = "funos-cfile: read: ";

    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC);
    if (fd < 0) {
        write(2, open_error, sizeof(open_error) - 1);
        return 1;
    }
    ssize_t written = write(fd, contents, sizeof(contents) - 1);
    close(fd);
    if (written != (ssize_t)(sizeof(contents) - 1)) {
        write(2, write_error, sizeof(write_error) - 1);
        return 2;
    }

    fd = open(path, O_RDONLY);
    if (fd < 0) {
        write(2, open_error, sizeof(open_error) - 1);
        return 3;
    }
    char buffer[64];
    ssize_t length = read(fd, buffer, sizeof(buffer) - 1);
    close(fd);
    if (length < 0) {
        write(2, read_error, sizeof(read_error) - 1);
        return 4;
    }
    write(1, prefix, sizeof(prefix) - 1);
    write(1, buffer, (size_t)length);
    return 0;
}
