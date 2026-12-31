#include <fcntl.h>
#include <stdio.h>
#include <string.h>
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

    const char replacement_source[] = "/rename-replace-source";
    const char replacement_target[] = "/rename-replace-target";
    const char source_contents[] = "new";
    const char target_contents[] = "old";
    fd = open(replacement_source, O_WRONLY | O_CREAT | O_TRUNC);
    if (fd < 0) {
        return 9;
    }
    if (write(fd, source_contents, sizeof(source_contents) - 1) != 3) {
        return 9;
    }
    close(fd);
    fd = open(replacement_target, O_WRONLY | O_CREAT | O_TRUNC);
    if (fd < 0) {
        return 10;
    }
    if (write(fd, target_contents, sizeof(target_contents) - 1) != 3) {
        return 10;
    }
    close(fd);
    if (rename(replacement_source, replacement_target) != 0) {
        const char replace_error[] = "capax-rename-replace: failed\n";
        write(2, replace_error, sizeof(replace_error) - 1);
        return 11;
    }
    fd = open(replacement_source, O_RDONLY);
    if (fd >= 0) {
        close(fd);
        return 12;
    }
    fd = open(replacement_target, O_RDONLY);
    if (fd < 0) {
        return 13;
    }
    length = read(fd, buffer, sizeof(buffer) - 1);
    close(fd);
    if (length != 3 || strncmp(buffer, source_contents, 3) != 0) {
        return 14;
    }
    const char replace_ok[] = "capax-rename-replace: ok\n";
    write(1, replace_ok, sizeof(replace_ok) - 1);

    const char append_path[] = "/append-test";
    fd = open(append_path, O_WRONLY | O_CREAT | O_TRUNC);
    if (fd < 0 || write(fd, "a", 1) != 1) {
        return 15;
    }
    close(fd);
    fd = open(append_path, O_WRONLY | O_APPEND);
    if (fd < 0 || write(fd, "b", 1) != 1) {
        return 16;
    }
    close(fd);
    fd = open(append_path, O_RDONLY);
    if (fd < 0) {
        return 17;
    }
    length = read(fd, buffer, sizeof(buffer) - 1);
    close(fd);
    if (length != 2 || strncmp(buffer, "ab", 2) != 0) {
        return 18;
    }
    fd = open(append_path, O_WRONLY | O_CREAT | O_EXCL);
    if (fd >= 0) {
        close(fd);
        return 19;
    }
    const char exclusive_path[] = "/exclusive-test";
    fd = open(exclusive_path, O_WRONLY | O_CREAT | O_EXCL);
    if (fd < 0) {
        return 20;
    }
    close(fd);
    const char append_ok[] = "capax-append: ok\n";
    write(1, append_ok, sizeof(append_ok) - 1);
    return 0;
}
