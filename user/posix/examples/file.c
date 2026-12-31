#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

int main(void) {
    const char path[] = "this-is-a-long-posix-file-name-that-exceeds-fifty-two-bytes.txt";
    const char renamed[] = "this-is-a-long-posix-file-name-after-rename.txt";
    const char contents[] = "capax-cfile: written from C\n";
    const char open_error[] = "capax-cfile: open failed\n";
    const char write_error[] = "capax-cfile: write failed\n";
    const char read_error[] = "capax-cfile: read failed\n";
    const char prefix[] = "capax-cfile: read: ";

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
    if (rename(path, renamed) != 0) {
        const char rename_error[] = "capax-rename: failed\n";
        write(2, rename_error, sizeof(rename_error) - 1);
        return 5;
    }
    if (open(path, O_RDONLY) >= 0) {
        const char stale[] = "capax-rename: old name still exists\n";
        write(2, stale, sizeof(stale) - 1);
        return 6;
    }
    fd = open(renamed, O_RDONLY);
    if (fd < 0) {
        const char missing[] = "capax-rename: renamed file missing\n";
        write(2, missing, sizeof(missing) - 1);
        return 7;
    }
    length = read(fd, buffer, sizeof(buffer) - 1);
    close(fd);
    if (length != (ssize_t)(sizeof(contents) - 1)) {
        return 8;
    }
    const char renamed_ok[] = "capax-rename: ok\n";
    write(1, renamed_ok, sizeof(renamed_ok) - 1);
    return 0;
}
