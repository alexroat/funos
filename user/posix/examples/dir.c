#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

int main(void) {
    const char mkdir_error[] = "capax-dir: mkdir failed\n";
    const char chdir_error[] = "capax-dir: chdir failed\n";
    const char getcwd_error[] = "capax-dir: getcwd failed\n";
    const char cwd_prefix[] = "capax-dir: cwd ";
    const char file_error[] = "capax-dir: file failed\n";
    const char unlink_error[] = "capax-dir: unlink failed\n";
    const char rmdir_error[] = "capax-dir: rmdir failed\n";
    const char ok[] = "capax-dir: ok\n";
    const char data[] = "d";

    if (mkdir("cdir", 0755) != 0) {
        write(2, mkdir_error, sizeof(mkdir_error) - 1);
        return 1;
    }
    if (chdir("cdir") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 2;
    }
    char cwd[64];
    if (getcwd(cwd, sizeof(cwd)) == 0) {
        write(2, getcwd_error, sizeof(getcwd_error) - 1);
        return 3;
    }
    size_t cwd_length = 0;
    while (cwd[cwd_length] != 0) {
        cwd_length++;
    }
    write(1, cwd_prefix, sizeof(cwd_prefix) - 1);
    write(1, cwd, cwd_length);
    write(1, "\n", 1);

    int fd = open("f", O_WRONLY | O_CREAT | O_TRUNC);
    if (fd < 0) {
        write(2, file_error, sizeof(file_error) - 1);
        return 4;
    }
    write(fd, data, sizeof(data) - 1);
    close(fd);
    if (unlink("f") != 0) {
        write(2, unlink_error, sizeof(unlink_error) - 1);
        return 5;
    }
    if (chdir("..") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 6;
    }
    if (rmdir("cdir") != 0) {
        write(2, rmdir_error, sizeof(rmdir_error) - 1);
        return 7;
    }
    write(1, ok, sizeof(ok) - 1);
    return 0;
}
