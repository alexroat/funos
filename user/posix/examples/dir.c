#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

int main(void) {
    const char mkdir_error[] = "capax-dir: mkdir failed\n";
    const char chdir_error[] = "capax-dir: chdir failed\n";
    const char getcwd_error[] = "capax-dir: getcwd failed\n";
    const char cwd_prefix[] = "capax-dir: cwd ";
    const char file_error[] = "capax-dir: file failed\n";
    const char unlink_error[] = "capax-dir: unlink failed\n";
    const char list_error[] = "capax-dir: long name not listed\n";
    const char rmdir_error[] = "capax-dir: rmdir failed\n";
    const char ok[] = "capax-dir: ok\n";
    const char data[] = "d";

    if (mkdir("this-is-a-long-directory-name-that-exceeds-fifty-two-bytes", 0755) != 0) {
        write(2, mkdir_error, sizeof(mkdir_error) - 1);
        return 1;
    }
    if (chdir("this-is-a-long-directory-name-that-exceeds-fifty-two-bytes") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 2;
    }
    char cwd[256];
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

    int fd = open("this-is-a-long-directory-file-name-that-exceeds-fifty-two-bytes.txt", O_WRONLY | O_CREAT | O_TRUNC);
    if (fd < 0) {
        write(2, file_error, sizeof(file_error) - 1);
        return 4;
    }
    write(fd, data, sizeof(data) - 1);
    close(fd);
    int listed = 0;
    DIR *directory = opendir(".");
    if (directory != 0) {
        struct dirent *entry;
        while ((entry = readdir(directory)) != 0) {
            if (strcmp(entry->d_name, "this-is-a-long-directory-file-name-that-exceeds-fifty-two-bytes.txt") == 0) {
                listed = 1;
            }
        }
        closedir(directory);
    }
    if (!listed) {
        write(2, list_error, sizeof(list_error) - 1);
        return 5;
    }
    if (unlink("this-is-a-long-directory-file-name-that-exceeds-fifty-two-bytes.txt") != 0) {
        write(2, unlink_error, sizeof(unlink_error) - 1);
        return 5;
    }
    if (chdir("..") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 6;
    }
    if (rmdir("this-is-a-long-directory-name-that-exceeds-fifty-two-bytes") != 0) {
        write(2, rmdir_error, sizeof(rmdir_error) - 1);
        return 7;
    }
    if (mkdir("rename-src-dir", 0755) != 0) {
        write(2, mkdir_error, sizeof(mkdir_error) - 1);
        return 8;
    }
    if (rename("rename-src-dir", "rename-dst-dir") != 0) {
        const char rename_error[] = "capax-dir: rename failed\n";
        write(2, rename_error, sizeof(rename_error) - 1);
        return 9;
    }
    if (chdir("rename-dst-dir") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 10;
    }
    if (chdir("..") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 11;
    }
    if (rmdir("rename-dst-dir") != 0) {
        write(2, rmdir_error, sizeof(rmdir_error) - 1);
        return 12;
    }
    if (mkdir("rename-parent-a", 0755) != 0) {
        write(2, mkdir_error, sizeof(mkdir_error) - 1);
        return 13;
    }
    if (mkdir("rename-parent-a/child", 0755) != 0) {
        write(2, mkdir_error, sizeof(mkdir_error) - 1);
        return 14;
    }
    if (rename("rename-parent-a/child", "rename-parent-b") != 0) {
        const char rename_error[] = "capax-dir: cross-parent rename failed\n";
        write(2, rename_error, sizeof(rename_error) - 1);
        return 15;
    }
    if (chdir("rename-parent-b") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 16;
    }
    if (chdir("..") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 17;
    }
    if (rmdir("rename-parent-b") != 0 || rmdir("rename-parent-a") != 0) {
        write(2, rmdir_error, sizeof(rmdir_error) - 1);
        return 18;
    }
    if (mkdir("cwd-src-dir", 0755) != 0) {
        write(2, mkdir_error, sizeof(mkdir_error) - 1);
        return 19;
    }
    if (chdir("cwd-src-dir") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 20;
    }
    if (rename("/cwd-src-dir", "/cwd-dst-dir") != 0) {
        const char rename_error[] = "capax-dir: cwd rename failed\n";
        write(2, rename_error, sizeof(rename_error) - 1);
        return 21;
    }
    if (getcwd(cwd, sizeof(cwd)) == 0 || strcmp(cwd, "/cwd-dst-dir") != 0) {
        const char cwd_rename_error[] = "capax-dir: cwd not renamed\n";
        write(2, cwd_rename_error, sizeof(cwd_rename_error) - 1);
        return 22;
    }
    if (chdir("..") != 0) {
        write(2, chdir_error, sizeof(chdir_error) - 1);
        return 23;
    }
    if (rmdir("cwd-dst-dir") != 0) {
        write(2, rmdir_error, sizeof(rmdir_error) - 1);
        return 24;
    }
    write(1, ok, sizeof(ok) - 1);
    return 0;
}
