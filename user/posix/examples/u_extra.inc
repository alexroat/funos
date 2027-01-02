#include <sys/wait.h>
#include <signal.h>
#include <capax.h>

#define CAPAX_CUT_LIMIT 1024

static int cut_parse_selection(const char *text, unsigned char *selected) {
    const char *cursor = text;
    if (*cursor == 0) {
        return -1;
    }
    while (*cursor != 0) {
        unsigned long start = 0;
        unsigned long end = 0;
        int has_start = 0;
        int has_end = 0;
        while (*cursor >= '0' && *cursor <= '9') {
            if (start > 1000000UL) {
                return -1;
            }
            start = start * 10 + (unsigned long)(*cursor - '0');
            cursor++;
            has_start = 1;
        }
        if (*cursor == '-') {
            cursor++;
            while (*cursor >= '0' && *cursor <= '9') {
                if (end > 1000000UL) {
                    return -1;
                }
                end = end * 10 + (unsigned long)(*cursor - '0');
                cursor++;
                has_end = 1;
            }
            if (!has_start) {
                start = 1;
            }
            if (!has_end) {
                end = CAPAX_CUT_LIMIT;
            }
            if (start == 0 || end == 0 || start > (unsigned long)CAPAX_CUT_LIMIT) {
                return -1;
            }
            if (end > (unsigned long)CAPAX_CUT_LIMIT) {
                end = CAPAX_CUT_LIMIT;
            }
            if (start > end) {
                return -1;
            }
        } else {
            if (!has_start || start == 0 ||
                start > (unsigned long)CAPAX_CUT_LIMIT) {
                return -1;
            }
            end = start;
        }
        for (unsigned long value = start; value <= end; value++) {
            selected[value] = 1;
        }
        if (*cursor == ',') {
            cursor++;
            if (*cursor == 0) {
                return -1;
            }
            continue;
        }
        if (*cursor != 0) {
            return -1;
        }
    }
    return 0;
}

static int cut_emit_line(const char *line, int length, int character_mode,
                         const unsigned char *selected, char delimiter,
                         int suppress) {
    char output[CAPAX_CUT_LIMIT + 2];
    int output_length = 0;
    if (character_mode) {
        for (int index = 0; index < length; index++) {
            int position = index + 1;
            if (position <= CAPAX_CUT_LIMIT && selected[position] &&
                output_length < CAPAX_CUT_LIMIT) {
                output[output_length++] = line[index];
            }
        }
        output[output_length++] = '\n';
        return write_all(STDOUT_FILENO, output, (size_t)output_length);
    }
    int has_delimiter = 0;
    for (int index = 0; index < length; index++) {
        if (line[index] == delimiter) {
            has_delimiter = 1;
            break;
        }
    }
    if (!has_delimiter) {
        if (suppress) {
            return 0;
        }
        if (length > CAPAX_CUT_LIMIT) {
            length = CAPAX_CUT_LIMIT;
        }
        for (int index = 0; index < length; index++) {
            output[output_length++] = line[index];
        }
        output[output_length++] = '\n';
        return write_all(STDOUT_FILENO, output, (size_t)output_length);
    }
    int field = 1;
    int start = 0;
    int first = 1;
    for (int index = 0; index <= length; index++) {
        if (index == length || line[index] == delimiter) {
            if (field <= CAPAX_CUT_LIMIT && selected[field]) {
                if (!first && output_length < CAPAX_CUT_LIMIT) {
                    output[output_length++] = delimiter;
                }
                for (int byte = start; byte < index && output_length < CAPAX_CUT_LIMIT;
                     byte++) {
                    output[output_length++] = line[byte];
                }
                first = 0;
            }
            field++;
            start = index + 1;
        }
    }
    output[output_length++] = '\n';
    return write_all(STDOUT_FILENO, output, (size_t)output_length);
}

static int cut_stream(int fd, int character_mode,
                      const unsigned char *selected, char delimiter,
                      int suppress) {
    char line[CAPAX_CUT_LIMIT];
    int length = 0;
    char buffer[128];
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            return -1;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t index = 0; index < count; index++) {
            char character = buffer[index];
            if (character == '\n') {
                if (cut_emit_line(line, length, character_mode, selected,
                                  delimiter, suppress) != 0) {
                    return -1;
                }
                length = 0;
            } else if (length < CAPAX_CUT_LIMIT - 1) {
                line[length++] = character;
            }
        }
    }
    if (length > 0 &&
        cut_emit_line(line, length, character_mode, selected, delimiter,
                      suppress) != 0) {
        return -1;
    }
    return 0;
}

static int utility_cut(int argc, char **argv) {
    int character_mode = 0;
    int field_mode = 0;
    int suppress = 0;
    char delimiter = '\t';
    unsigned char selected[CAPAX_CUT_LIMIT + 1];
    for (int index = 0; index <= CAPAX_CUT_LIMIT; index++) {
        selected[index] = 0;
    }
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-s") == 0) {
            suppress = 1;
            index++;
            continue;
        }
        if (strcmp(argv[index], "-d") == 0) {
            if (index + 1 >= argc || argv[index + 1][0] == 0) {
                print_text("capax-u: cut failed\n");
                return 1;
            }
            delimiter = argv[index + 1][0];
            index += 2;
            continue;
        }
        if (strncmp(argv[index], "-d", 2) == 0 && argv[index][2] != 0) {
            delimiter = argv[index][2];
            index++;
            continue;
        }
        const char *list = 0;
        if (strcmp(argv[index], "-c") == 0) {
            if (index + 1 >= argc) {
                print_text("capax-u: cut failed\n");
                return 1;
            }
            list = argv[index + 1];
            index += 2;
            character_mode = 1;
        } else if (strncmp(argv[index], "-c", 2) == 0 && argv[index][2] != 0) {
            list = argv[index] + 2;
            index++;
            character_mode = 1;
        } else if (strcmp(argv[index], "-f") == 0) {
            if (index + 1 >= argc) {
                print_text("capax-u: cut failed\n");
                return 1;
            }
            list = argv[index + 1];
            index += 2;
            field_mode = 1;
        } else if (strncmp(argv[index], "-f", 2) == 0 && argv[index][2] != 0) {
            list = argv[index] + 2;
            index++;
            field_mode = 1;
        } else {
            print_text("capax-u: cut failed\n");
            return 1;
        }
        if (character_mode && field_mode) {
            print_text("capax-u: cut failed\n");
            return 1;
        }
        if (cut_parse_selection(list, selected) != 0) {
            print_text("capax-u: cut failed\n");
            return 1;
        }
    }
    if (character_mode == field_mode || (suppress && !field_mode)) {
        print_text("capax-u: cut failed\n");
        return 1;
    }
    if (index >= argc) {
        return cut_stream(STDIN_FILENO, character_mode, selected, delimiter,
                          suppress) == 0 ? 0 : 1;
    }
    int uses_stdin = 0;
    for (int file_index = index; file_index < argc; file_index++) {
        if (strcmp(argv[file_index], "-") == 0) {
            uses_stdin = 1;
        }
    }
    (void)uses_stdin;
    for (int file_index = index; file_index < argc; file_index++) {
        if (strcmp(argv[file_index], "-") == 0) {
            if (cut_stream(STDIN_FILENO, character_mode, selected, delimiter,
                           suppress) != 0) {
                print_text("capax-u: cut failed\n");
                return 1;
            }
            continue;
        }
        int file = open(argv[file_index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: cut failed\n");
            return 1;
        }
        int result = cut_stream(file, character_mode, selected, delimiter,
                                suppress);
        close(file);
        if (result != 0) {
            print_text("capax-u: cut failed\n");
            return 1;
        }
    }
    return 0;
}

static int uniq_emit(const char *line, unsigned long count, int count_mode,
                     int repeated_only, int unique_only) {
    int show = 1;
    if (repeated_only) {
        show = count > 1;
    } else if (unique_only) {
        show = count == 1;
    }
    if (!show) {
        return 0;
    }
    char output[CAPAX_CUT_LIMIT + 32];
    int length = 0;
    if (count_mode) {
        length = append_decimal(output, length, (int)sizeof(output), count);
        output[length++] = ' ';
    }
    while (*line != 0 && length < (int)sizeof(output)) {
        output[length++] = *line++;
    }
    if (length < (int)sizeof(output)) {
        output[length++] = '\n';
    }
    return write_all(STDOUT_FILENO, output, (size_t)length);
}

static int utility_uniq(int argc, char **argv) {
    int count_mode = 0;
    int repeated_only = 0;
    int unique_only = 0;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        for (size_t letter = 1; argv[index][letter] != 0; letter++) {
            if (argv[index][letter] == 'c') {
                count_mode = 1;
            } else if (argv[index][letter] == 'd') {
                repeated_only = 1;
            } else if (argv[index][letter] == 'u') {
                unique_only = 1;
            } else {
                print_text("capax-u: uniq failed\n");
                return 1;
            }
        }
        index++;
    }
    if (index + 1 < argc) {
        print_text("capax-u: uniq failed\n");
        return 1;
    }
    int file = STDIN_FILENO;
    if (index < argc) {
        file = open(argv[index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: uniq failed\n");
            return 1;
        }
    }
    char previous[CAPAX_CUT_LIMIT];
    char line[CAPAX_CUT_LIMIT];
    int previous_length = 0;
    int line_length = 0;
    int have_previous = 0;
    unsigned long repeated = 0;
    char buffer[128];
    int result = 0;
    for (;;) {
        ssize_t count = read(file, buffer, sizeof(buffer));
        if (count < 0) {
            result = -1;
            break;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t cursor = 0; cursor < count; cursor++) {
            if (buffer[cursor] == '\n') {
                line[line_length] = 0;
                if (have_previous && line_length == previous_length &&
                    strcmp(line, previous) == 0) {
                    repeated++;
                } else {
                    if (have_previous &&
                        uniq_emit(previous, repeated, count_mode, repeated_only,
                                  unique_only) != 0) {
                        result = -1;
                    }
                    previous_length = line_length;
                    for (int i = 0; i < line_length; i++) {
                        previous[i] = line[i];
                    }
                    previous[previous_length] = 0;
                    repeated = 1;
                    have_previous = 1;
                }
                line_length = 0;
                if (result != 0) {
                    break;
                }
            } else if (line_length < CAPAX_CUT_LIMIT - 1) {
                line[line_length++] = buffer[cursor];
            }
        }
        if (result != 0) {
            break;
        }
    }
    if (result == 0 && line_length > 0) {
        line[line_length] = 0;
        if (have_previous && line_length == previous_length &&
            strcmp(line, previous) == 0) {
            repeated++;
        } else {
            if (have_previous &&
                uniq_emit(previous, repeated, count_mode, repeated_only,
                          unique_only) != 0) {
                result = -1;
            }
            previous_length = line_length;
            for (int i = 0; i < line_length; i++) {
                previous[i] = line[i];
            }
            previous[previous_length] = 0;
            repeated = 1;
            have_previous = 1;
        }
    }
    if (result == 0 && have_previous &&
        uniq_emit(previous, repeated, count_mode, repeated_only,
                  unique_only) != 0) {
        result = -1;
    }
    if (file != STDIN_FILENO) {
        close(file);
    }
    if (result != 0) {
        print_text("capax-u: uniq failed\n");
        return 1;
    }
    return 0;
}

static int utility_tee(int argc, char **argv) {
    int append = 0;
    int index = 2;
    if (index < argc && strcmp(argv[index], "-a") == 0) {
        append = 1;
        index++;
    }
    int outputs[16];
    int output_count = 0;
    for (int file_index = index; file_index < argc; file_index++) {
        if (output_count >= 16) {
            print_text("capax-u: tee failed\n");
            return 1;
        }
        int flags = O_WRONLY | O_CREAT | (append ? O_APPEND : O_TRUNC);
        int file = open(argv[file_index], flags);
        if (file < 0) {
            for (int close_index = 0; close_index < output_count; close_index++) {
                close(outputs[close_index]);
            }
            print_text("capax-u: tee failed\n");
            return 1;
        }
        outputs[output_count++] = file;
    }
    char buffer[128];
    int result = 0;
    for (;;) {
        ssize_t count = read(STDIN_FILENO, buffer, sizeof(buffer));
        if (count < 0) {
            result = -1;
            break;
        }
        if (count == 0) {
            break;
        }
        if (write_all(STDOUT_FILENO, buffer, (size_t)count) != 0) {
            result = -1;
            break;
        }
        for (int output = 0; output < output_count; output++) {
            if (write_all(outputs[output], buffer, (size_t)count) != 0) {
                result = -1;
                break;
            }
        }
        if (result != 0) {
            break;
        }
    }
    for (int output = 0; output < output_count; output++) {
        close(outputs[output]);
    }
    if (result != 0) {
        print_text("capax-u: tee failed\n");
        return 1;
    }
    return 0;
}

static int find_pattern_match(const char *pattern, const char *text) {
    while (*pattern != 0) {
        if (*pattern == '*') {
            while (*pattern == '*') {
                pattern++;
            }
            if (*pattern == 0) {
                return 1;
            }
            for (;;) {
                if (find_pattern_match(pattern, text)) {
                    return 1;
                }
                if (*text == 0) {
                    return 0;
                }
                text++;
            }
        }
        if (*pattern == '?') {
            if (*text == 0) {
                return 0;
            }
            pattern++;
            text++;
            continue;
        }
        if (*pattern == '[') {
            const char *cursor = pattern + 1;
            int negate = 0;
            if (*cursor == '!' || *cursor == '^') {
                negate = 1;
                cursor++;
            }
            int matched = 0;
            int first = 1;
            const char *end = 0;
            while (*cursor != 0) {
                if (*cursor == ']' && !first) {
                    end = cursor + 1;
                    break;
                }
                first = 0;
                unsigned char low = (unsigned char)*cursor++;
                unsigned char high = low;
                if (*cursor == '-' && cursor[1] != 0 && cursor[1] != ']') {
                    high = (unsigned char)cursor[1];
                    cursor += 2;
                }
                if (*text != 0) {
                    unsigned char current = (unsigned char)*text;
                    if (current >= low && current <= high) {
                        matched = 1;
                    }
                }
            }
            if (end != 0) {
                if (*text == 0 || ((matched != 0) == (negate != 0))) {
                    return 0;
                }
                pattern = end;
                text++;
                continue;
            }
        }
        if (*pattern != *text) {
            return 0;
        }
        pattern++;
        text++;
    }
    return *text == 0;
}

static const char *find_base_name(const char *path) {
    const char *name = path;
    for (const char *cursor = path; *cursor != 0; cursor++) {
        if (*cursor == '/') {
            name = cursor + 1;
        }
    }
    return *name == 0 ? path : name;
}

static int find_visit(const char *path, int depth, const char *pattern,
                      char type, int *failed) {
    struct stat info;
    if (stat(path, &info) != 0) {
        *failed = 1;
        return 0;
    }
    int is_directory = (info.st_mode & S_IFMT) == S_IFDIR;
    int is_regular = (info.st_mode & S_IFMT) == S_IFREG;
    int matches = 1;
    if (pattern != 0 && !find_pattern_match(pattern, find_base_name(path))) {
        matches = 0;
    }
    if (type == 'f' && !is_regular) {
        matches = 0;
    }
    if (type == 'd' && !is_directory) {
        matches = 0;
    }
    if (matches) {
        if (write_all(STDOUT_FILENO, path, strlen(path)) != 0 ||
            write_all(STDOUT_FILENO, "\n", 1) != 0) {
            *failed = 1;
            return 0;
        }
    }
    if (!is_directory || depth >= 64) {
        return 0;
    }
    DIR *directory = opendir(path);
    if (directory == 0) {
        *failed = 1;
        return 0;
    }
    struct dirent *entry;
    while ((entry = readdir(directory)) != 0) {
        if (strcmp(entry->d_name, ".") == 0 || strcmp(entry->d_name, "..") == 0) {
            continue;
        }
        char child[256];
        int length = 0;
        length = append_text(child, length, (int)sizeof(child), path);
        if (length == 0 || child[length - 1] != '/') {
            length = append_text(child, length, (int)sizeof(child), "/");
        }
        length = append_text(child, length, (int)sizeof(child), entry->d_name);
        if (length >= (int)sizeof(child) - 1) {
            *failed = 1;
            continue;
        }
        find_visit(child, depth + 1, pattern, type, failed);
    }
    closedir(directory);
    return 0;
}

static int utility_find(int argc, char **argv) {
    const char *path = ".";
    const char *pattern = 0;
    char type = 0;
    int index = 2;
    if (index < argc && argv[index][0] != '-') {
        path = argv[index++];
    }
    while (index < argc) {
        if (strcmp(argv[index], "-name") == 0 && index + 1 < argc) {
            pattern = argv[index + 1];
            index += 2;
        } else if (strcmp(argv[index], "-type") == 0 && index + 1 < argc &&
                   argv[index + 1][0] != 0 && argv[index + 1][1] == 0 &&
                   (argv[index + 1][0] == 'f' || argv[index + 1][0] == 'd')) {
            type = argv[index + 1][0];
            index += 2;
        } else {
            print_text("capax-u: find failed\n");
            return 1;
        }
    }
    int failed = 0;
    find_visit(path, 0, pattern, type, &failed);
    if (failed) {
        print_text("capax-u: find failed\n");
        return 1;
    }
    return 0;
}

static int xargs_read_input(char *buffer, size_t capacity) {
    size_t length = 0;
    while (length + 1 < capacity) {
        ssize_t count = read(STDIN_FILENO, buffer + length, capacity - 1 - length);
        if (count < 0) {
            return -1;
        }
        if (count == 0) {
            break;
        }
        length += (size_t)count;
    }
    buffer[length] = 0;
    return (int)length;
}

static int xargs_tokenize(char *input, char **tokens, int maximum) {
    char *read = input;
    char *write = input;
    int count = 0;
    while (*read != 0) {
        while (*read == ' ' || *read == '\t' || *read == '\n' ||
               *read == '\r') {
            read++;
        }
        if (*read == 0) {
            break;
        }
        if (count >= maximum) {
            return -1;
        }
        char *start = write;
        while (*read != 0 && *read != ' ' && *read != '\t' &&
               *read != '\n' && *read != '\r') {
            if (*read == '\'' || *read == '"') {
                char quote = *read++;
                while (*read != 0 && *read != quote) {
                    if (quote == '"' && *read == '\\' && read[1] != 0) {
                        read++;
                    }
                    *write++ = *read++;
                }
                if (*read == quote) {
                    read++;
                }
            } else if (*read == '\\' && read[1] != 0) {
                read++;
                *write++ = *read++;
            } else {
                *write++ = *read++;
            }
        }
        while (*read == ' ' || *read == '\t' || *read == '\n' ||
               *read == '\r') {
            read++;
        }
        *write++ = 0;
        tokens[count++] = start;
    }
    return count;
}

static int xargs_run_batch(const char *command, char **base_arguments,
                           int base_count, char **tokens, int token_start,
                           int token_count) {
    char *child[160];
    int count = 0;
    child[count++] = (char *)"u";
    child[count++] = (char *)command;
    for (int index = 0; index < base_count; index++) {
        if (count + token_count + 2 >= 160) {
            print_text("capax-u: xargs failed\n");
            return 1;
        }
        child[count++] = base_arguments[index];
    }
    for (int index = 0; index < token_count; index++) {
        child[count++] = tokens[token_start + index];
    }
    child[count] = 0;
    pid_t child_pid = fork();
    if (child_pid == 0) {
        execv("u", child);
        _exit(127);
    }
    if (child_pid < 0) {
        return 1;
    }
    int status = 0;
    if (waitpid(child_pid, &status, 0) != child_pid || !WIFEXITED(status) ||
        WEXITSTATUS(status) != 0) {
        return 1;
    }
    return 0;
}

static int utility_xargs(int argc, char **argv) {
    int batch = 128;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-n") == 0 && index + 1 < argc) {
            if (parse_decimal(argv[index + 1], &batch) != 0 || batch <= 0 ||
                batch > 128) {
                print_text("capax-u: xargs failed\n");
                return 1;
            }
            index += 2;
            continue;
        }
        if (strncmp(argv[index], "-n", 2) == 0 && argv[index][2] != 0) {
            if (parse_decimal(argv[index] + 2, &batch) != 0 || batch <= 0 ||
                batch > 128) {
                print_text("capax-u: xargs failed\n");
                return 1;
            }
            index++;
            continue;
        }
        print_text("capax-u: xargs failed\n");
        return 1;
    }
    const char *command = "echo";
    char **base_arguments = argv + index;
    int base_count = 0;
    if (index < argc) {
        command = argv[index];
        index++;
        base_arguments = argv + index;
        base_count = argc - index;
        if (base_count > 64) {
            print_text("capax-u: xargs failed\n");
            return 1;
        }
    }
    char input[4096];
    if (xargs_read_input(input, sizeof(input)) < 0) {
        print_text("capax-u: xargs failed\n");
        return 1;
    }
    char *tokens[128];
    int token_count = xargs_tokenize(input, tokens, 128);
    if (token_count < 0) {
        print_text("capax-u: xargs failed\n");
        return 1;
    }
    int result = 0;
    if (token_count == 0) {
        result = xargs_run_batch(command, base_arguments, base_count, tokens, 0, 0);
    } else {
        for (int start = 0; start < token_count; start += batch) {
            int count = token_count - start;
            if (count > batch) {
                count = batch;
            }
            if (xargs_run_batch(command, base_arguments, base_count, tokens,
                                start, count) != 0) {
                result = 1;
            }
        }
    }
    if (result != 0) {
        print_text("capax-u: xargs failed\n");
        return 1;
    }
    return 0;
}

static int od_append_hex(char *buffer, int length, int capacity,
                         unsigned char value) {
    static const char digits[] = "0123456789abcdef";
    if (length + 2 >= capacity) {
        return -1;
    }
    buffer[length++] = digits[value >> 4];
    buffer[length++] = digits[value & 15];
    return length;
}

static int od_emit(const unsigned char *data, size_t count,
                   unsigned long address, int no_address, int character_mode) {
    char output[160];
    int length = 0;
    if (!no_address) {
        static const char digits[] = "0123456789abcdef";
        for (int shift = 28; shift >= 0; shift -= 4) {
            output[length++] = digits[(address >> shift) & 15];
        }
        output[length++] = ' ';
    }
    if (character_mode) {
        for (size_t index = 0; index < count; index++) {
            unsigned char byte = data[index];
            if (index > 0 && length + 1 < (int)sizeof(output)) {
                output[length++] = ' ';
            }
            if (byte >= 0x20 && byte <= 0x7e) {
                output[length++] = (char)byte;
            } else if (byte == '\n' && length + 2 < (int)sizeof(output)) {
                output[length++] = '\\';
                output[length++] = 'n';
            } else if (byte == '\t' && length + 2 < (int)sizeof(output)) {
                output[length++] = '\\';
                output[length++] = 't';
            } else if (byte == '\r' && length + 2 < (int)sizeof(output)) {
                output[length++] = '\\';
                output[length++] = 'r';
            } else {
                length = od_append_hex(output, length, (int)sizeof(output), byte);
                if (length < 0) {
                    return -1;
                }
            }
        }
    } else {
        for (size_t index = 0; index < count; index++) {
            if (index > 0) {
                if (length + 1 >= (int)sizeof(output)) {
                    return -1;
                }
                output[length++] = ' ';
            }
            length = od_append_hex(output, length, (int)sizeof(output), data[index]);
            if (length < 0) {
                return -1;
            }
        }
    }
    output[length++] = '\n';
    return write_all(STDOUT_FILENO, output, (size_t)length);
}

static int od_stream(int fd, int no_address, int character_mode,
                     unsigned long *address) {
    unsigned char buffer[16];
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            return -1;
        }
        if (count == 0) {
            break;
        }
        if (od_emit(buffer, (size_t)count, *address, no_address,
                    character_mode) != 0) {
            return -1;
        }
        *address += (unsigned long)count;
    }
    return 0;
}

static int utility_od(int argc, char **argv) {
    int no_address = 0;
    int character_mode = 0;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-An") == 0 ||
            (strcmp(argv[index], "-A") == 0 && index + 1 < argc &&
             strcmp(argv[index + 1], "n") == 0)) {
            no_address = 1;
            index += strcmp(argv[index], "-An") == 0 ? 1 : 2;
            continue;
        }
        if (strcmp(argv[index], "-tx1") == 0 ||
            (strcmp(argv[index], "-t") == 0 && index + 1 < argc &&
             strcmp(argv[index + 1], "x1") == 0)) {
            character_mode = 0;
            index += strcmp(argv[index], "-tx1") == 0 ? 1 : 2;
            continue;
        }
        if (strcmp(argv[index], "-tc") == 0 ||
            (strcmp(argv[index], "-t") == 0 && index + 1 < argc &&
             strcmp(argv[index + 1], "c") == 0)) {
            character_mode = 1;
            index += strcmp(argv[index], "-tc") == 0 ? 1 : 2;
            continue;
        }
        print_text("capax-u: od failed\n");
        return 1;
    }
    unsigned long address = 0;
    if (index >= argc) {
        return od_stream(STDIN_FILENO, no_address, character_mode, &address) == 0
                   ? 0
                   : 1;
    }
    for (int file_index = index; file_index < argc; file_index++) {
        int file = open(argv[file_index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: od failed\n");
            return 1;
        }
        int result = od_stream(file, no_address, character_mode, &address);
        close(file);
        if (result != 0) {
            print_text("capax-u: od failed\n");
            return 1;
        }
    }
    return 0;
}

static int rev_stream(int fd) {
    char line[CAPAX_CUT_LIMIT];
    int length = 0;
    char buffer[128];
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            return -1;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t index = 0; index < count; index++) {
            if (buffer[index] == '\n') {
                for (int position = length - 1; position >= 0; position--) {
                    if (write_all(STDOUT_FILENO, &line[position], 1) != 0) {
                        return -1;
                    }
                }
                if (write_all(STDOUT_FILENO, "\n", 1) != 0) {
                    return -1;
                }
                length = 0;
            } else if (length < CAPAX_CUT_LIMIT - 1) {
                line[length++] = buffer[index];
            }
        }
    }
    if (length > 0) {
        for (int position = length - 1; position >= 0; position--) {
            if (write_all(STDOUT_FILENO, &line[position], 1) != 0) {
                return -1;
            }
        }
        if (write_all(STDOUT_FILENO, "\n", 1) != 0) {
            return -1;
        }
    }
    return 0;
}

static int utility_rev(int argc, char **argv) {
    int index = 2;
    if (index < argc && strcmp(argv[index], "--") == 0) {
        index++;
    }
    if (index + 1 < argc) {
        print_text("capax-u: rev failed\n");
        return 1;
    }
    int file = STDIN_FILENO;
    if (index < argc && strcmp(argv[index], "-") != 0) {
        file = open(argv[index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: rev failed\n");
            return 1;
        }
    }
    int result = rev_stream(file);
    if (file != STDIN_FILENO) {
        close(file);
    }
    if (result != 0) {
        print_text("capax-u: rev failed\n");
        return 1;
    }
    return 0;
}

static int tac_stream(int fd) {
    size_t capacity = 4096;
    size_t length = 0;
    char *data = (char *)malloc(capacity);
    if (data == 0) {
        return -1;
    }
    for (;;) {
        if (length == capacity) {
            size_t next = capacity * 2;
            if (next > 1024 * 1024) {
                free(data);
                return -1;
            }
            char *grown = (char *)realloc(data, next);
            if (grown == 0) {
                free(data);
                return -1;
            }
            data = grown;
            capacity = next;
        }
        ssize_t count = read(fd, data + length, capacity - length);
        if (count < 0) {
            free(data);
            return -1;
        }
        if (count == 0) {
            break;
        }
        length += (size_t)count;
    }
    size_t end = length;
    while (end > 0) {
        if (data[end - 1] == '\n') {
            end--;
        }
        size_t start = end;
        while (start > 0 && data[start - 1] != '\n') {
            start--;
        }
        if (write_all(STDOUT_FILENO, data + start, end - start) != 0 ||
            write_all(STDOUT_FILENO, "\n", 1) != 0) {
            free(data);
            return -1;
        }
        if (start == 0) {
            break;
        }
        end = start - 1;
    }
    free(data);
    return 0;
}

static int utility_tac(int argc, char **argv) {
    int index = 2;
    if (index < argc && strcmp(argv[index], "--") == 0) {
        index++;
    }
    if (index + 1 < argc) {
        print_text("capax-u: tac failed\n");
        return 1;
    }
    int file = STDIN_FILENO;
    if (index < argc && strcmp(argv[index], "-") != 0) {
        file = open(argv[index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: tac failed\n");
            return 1;
        }
    }
    int result = tac_stream(file);
    if (file != STDIN_FILENO) {
        close(file);
    }
    if (result != 0) {
        print_text("capax-u: tac failed\n");
        return 1;
    }
    return 0;
}

static int full_put(int fd, char *buffer, int *length, int capacity, char byte) {
    if (*length >= capacity) {
        if (write_all(fd, buffer, (size_t)*length) != 0) {
            return -1;
        }
        *length = 0;
    }
    buffer[(*length)++] = byte;
    return 0;
}

static int fold_stream(int fd, int width) {
    char output[128];
    int output_length = 0;
    int column = 0;
    char buffer[128];
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            return -1;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t index = 0; index < count; index++) {
            char byte = buffer[index];
            if (byte == '\n') {
                if (full_put(STDOUT_FILENO, output, &output_length,
                             (int)sizeof(output), '\n') != 0) {
                    return -1;
                }
                column = 0;
            } else {
                if (width > 0 && column >= width) {
                    if (full_put(STDOUT_FILENO, output, &output_length,
                                 (int)sizeof(output), '\n') != 0) {
                        return -1;
                    }
                    column = 0;
                }
                if (full_put(STDOUT_FILENO, output, &output_length,
                             (int)sizeof(output), byte) != 0) {
                    return -1;
                }
                column++;
            }
        }
    }
    if (output_length > 0 && write_all(STDOUT_FILENO, output,
                                       (size_t)output_length) != 0) {
        return -1;
    }
    return 0;
}

static int utility_fold(int argc, char **argv) {
    int width = 80;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-w") == 0 && index + 1 < argc) {
            if (parse_decimal(argv[index + 1], &width) != 0 || width <= 0) {
                print_text("capax-u: fold failed\n");
                return 1;
            }
            index += 2;
            continue;
        }
        if (strncmp(argv[index], "-w", 2) == 0 && argv[index][2] != 0) {
            if (parse_decimal(argv[index] + 2, &width) != 0 || width <= 0) {
                print_text("capax-u: fold failed\n");
                return 1;
            }
            index++;
            continue;
        }
        print_text("capax-u: fold failed\n");
        return 1;
    }
    if (index + 1 < argc) {
        print_text("capax-u: fold failed\n");
        return 1;
    }
    int file = STDIN_FILENO;
    if (index < argc && strcmp(argv[index], "-") != 0) {
        file = open(argv[index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: fold failed\n");
            return 1;
        }
    }
    int result = fold_stream(file, width);
    if (file != STDIN_FILENO) {
        close(file);
    }
    if (result != 0) {
        print_text("capax-u: fold failed\n");
        return 1;
    }
    return 0;
}

static int nl_emit(unsigned long number, const char *line, int length,
                   int number_this) {
    char output[CAPAX_CUT_LIMIT + 32];
    int output_length = 0;
    if (number_this) {
        char digits[24];
        int count = 0;
        do {
            digits[count++] = (char)('0' + (number % 10));
            number /= 10;
        } while (number != 0);
        for (int pad = count; pad < 6; pad++) {
            output[output_length++] = ' ';
        }
        while (count > 0) {
            output[output_length++] = digits[--count];
        }
        output[output_length++] = '\t';
    }
    for (int index = 0; index < length; index++) {
        output[output_length++] = line[index];
    }
    output[output_length++] = '\n';
    return write_all(STDOUT_FILENO, output, (size_t)output_length);
}

static int utility_nl(int argc, char **argv) {
    int number_all = 0;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-ba") == 0) {
            number_all = 1;
            index++;
            continue;
        }
        if (strcmp(argv[index], "-bt") == 0) {
            number_all = 0;
            index++;
            continue;
        }
        print_text("capax-u: nl failed\n");
        return 1;
    }
    if (index + 1 < argc) {
        print_text("capax-u: nl failed\n");
        return 1;
    }
    int file = STDIN_FILENO;
    if (index < argc && strcmp(argv[index], "-") != 0) {
        file = open(argv[index], O_RDONLY);
        if (file < 0) {
            print_text("capax-u: nl failed\n");
            return 1;
        }
    }
    char line[CAPAX_CUT_LIMIT];
    int length = 0;
    char buffer[128];
    unsigned long number = 0;
    int result = 0;
    for (;;) {
        ssize_t count = read(file, buffer, sizeof(buffer));
        if (count < 0) {
            result = -1;
            break;
        }
        if (count == 0) {
            break;
        }
        for (ssize_t cursor = 0; cursor < count; cursor++) {
            if (buffer[cursor] == '\n') {
                int number_this = number_all || length > 0;
                if (number_this) {
                    number++;
                }
                if (nl_emit(number, line, length, number_this) != 0) {
                    result = -1;
                    break;
                }
                length = 0;
            } else if (length < CAPAX_CUT_LIMIT - 1) {
                line[length++] = buffer[cursor];
            }
        }
        if (result != 0) {
            break;
        }
    }
    if (result == 0 && length > 0) {
        number++;
        if (nl_emit(number, line, length, 1) != 0) {
            result = -1;
        }
    }
    if (file != STDIN_FILENO) {
        close(file);
    }
    if (result != 0) {
        print_text("capax-u: nl failed\n");
        return 1;
    }
    return 0;
}

static int utility_paste(int argc, char **argv) {
    char delimiter = '\t';
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-d") == 0 && index + 1 < argc &&
            argv[index + 1][0] != 0) {
            delimiter = argv[index + 1][0];
            index += 2;
            continue;
        }
        if (strncmp(argv[index], "-d", 2) == 0 && argv[index][2] != 0) {
            delimiter = argv[index][2];
            index++;
            continue;
        }
        print_text("capax-u: paste failed\n");
        return 1;
    }
    if (index >= argc) {
        print_text("capax-u: paste failed\n");
        return 1;
    }
    if (argc - index > 8) {
        print_text("capax-u: paste failed\n");
        return 1;
    }
    FILE *files[8];
    int count = argc - index;
    for (int file_index = 0; file_index < count; file_index++) {
        if (strcmp(argv[index + file_index], "-") == 0) {
            files[file_index] = stdin;
        } else {
            files[file_index] = fopen(argv[index + file_index], "r");
        }
        if (files[file_index] == 0) {
            for (int close_index = 0; close_index < file_index; close_index++) {
                if (files[close_index] != stdin) {
                    fclose(files[close_index]);
                }
            }
            print_text("capax-u: paste failed\n");
            return 1;
        }
    }
    char lines[8][CAPAX_CUT_LIMIT];
    int eof[8];
    for (int file_index = 0; file_index < count; file_index++) {
        eof[file_index] = 0;
    }
    int result = 0;
    for (;;) {
        int active = 0;
        for (int file_index = 0; file_index < count; file_index++) {
            lines[file_index][0] = 0;
            if (eof[file_index]) {
                continue;
            }
            if (fgets(lines[file_index], (int)sizeof(lines[file_index]),
                      files[file_index]) == 0) {
                eof[file_index] = 1;
                continue;
            }
            active = 1;
            size_t length = strlen(lines[file_index]);
            while (length > 0 && (lines[file_index][length - 1] == '\n' ||
                                  lines[file_index][length - 1] == '\r')) {
                lines[file_index][--length] = 0;
            }
        }
        if (!active) {
            break;
        }
        for (int file_index = 0; file_index < count; file_index++) {
            if (file_index > 0 &&
                write_all(STDOUT_FILENO, &delimiter, 1) != 0) {
                result = -1;
                break;
            }
            if (lines[file_index][0] != 0 &&
                write_all(STDOUT_FILENO, lines[file_index],
                          strlen(lines[file_index])) != 0) {
                result = -1;
                break;
            }
        }
        if (result != 0 || write_all(STDOUT_FILENO, "\n", 1) != 0) {
            result = -1;
            break;
        }
    }
    for (int file_index = 0; file_index < count; file_index++) {
        if (files[file_index] != stdin) {
            fclose(files[file_index]);
        }
    }
    if (result != 0) {
        print_text("capax-u: paste failed\n");
        return 1;
    }
    return 0;
}

static int utility_yes(int argc, char **argv) {
    const char *word = argc > 2 ? argv[2] : "y";
    size_t length = strlen(word);
    for (;;) {
        if (write_all(STDOUT_FILENO, word, length) != 0 ||
            write_all(STDOUT_FILENO, "\n", 1) != 0) {
            return 1;
        }
    }
}

#define SED_LINE_MAX 4096
#define SED_MAX_COMMANDS 64

struct sed_address {
    int type;
    long number;
    const char *regex;
};

struct sed_command {
    char type;
    struct sed_address first;
    struct sed_address second;
    int has_second;
    int negate;
    int active;
    const char *regex;
    const char *replacement;
    int global;
    int print;
};

static const char *sed_atom_end(const char *pattern) {
    if (*pattern == '\\') {
        return pattern[1] != 0 ? pattern + 2 : pattern + 1;
    }
    if (*pattern == '[') {
        const char *cursor = pattern + 1;
        if (*cursor == '^' || *cursor == '!') {
            cursor++;
        }
        if (*cursor == ']') {
            cursor++;
        }
        while (*cursor != 0 && *cursor != ']') {
            if (*cursor == '\\' && cursor[1] != 0) {
                cursor += 2;
            } else {
                cursor++;
            }
        }
        if (*cursor == ']') {
            return cursor + 1;
        }
        return pattern + 1;
    }
    return pattern + 1;
}

static int sed_atom_matches(const char *atom, const char *atom_end,
                            unsigned char value) {
    if (atom[0] == '\\') {
        return atom[1] != 0 && (unsigned char)atom[1] == value;
    }
    if (atom[0] == '.') {
        return 1;
    }
    if (atom[0] == '[' && atom_end > atom + 1) {
        const char *cursor = atom + 1;
        const char *limit = atom_end - 1;
        int negate = 0;
        if (cursor < limit && (*cursor == '^' || *cursor == '!')) {
            negate = 1;
            cursor++;
        }
        int matched = 0;
        while (cursor < limit) {
            if (*cursor == ']' && cursor == atom + 1) {
                if (value == ']') {
                    matched = 1;
                }
                cursor++;
                continue;
            }
            unsigned char low = (unsigned char)*cursor++;
            unsigned char high = low;
            if (cursor + 1 < limit && *cursor == '-' && cursor[1] != 0) {
                high = (unsigned char)cursor[1];
                cursor += 2;
            }
            if (value >= low && value <= high) {
                matched = 1;
            }
        }
        return negate ? !matched : matched;
    }
    return (unsigned char)atom[0] == value;
}

static int sed_match_here(const char *pattern, const char *text,
                          const char **end) {
    if (*pattern == 0) {
        *end = text;
        return 1;
    }
    if (pattern[0] == '$' && pattern[1] == 0) {
        if (*text == 0) {
            *end = text;
            return 1;
        }
        return 0;
    }
    const char *atom_end = sed_atom_end(pattern);
    if (atom_end == pattern) {
        return 0;
    }
    if (*atom_end == '*') {
        const char *rest = atom_end + 1;
        const char *cursor = text;
        for (;;) {
            if (sed_match_here(rest, cursor, end)) {
                return 1;
            }
            if (*cursor == 0 ||
                !sed_atom_matches(pattern, atom_end, (unsigned char)*cursor)) {
                return 0;
            }
            cursor++;
        }
    }
    if (*text == 0 ||
        !sed_atom_matches(pattern, atom_end, (unsigned char)*text)) {
        return 0;
    }
    return sed_match_here(atom_end, text + 1, end);
}

static int sed_search(const char *pattern, const char *text,
                      const char **match_start, const char **match_end) {
    int anchored = pattern[0] == '^';
    const char *regex = anchored ? pattern + 1 : pattern;
    for (const char *start = text;; start++) {
        const char *end = 0;
        if (sed_match_here(regex, start, &end)) {
            *match_start = start;
            *match_end = end;
            return 1;
        }
        if (anchored || *start == 0) {
            return 0;
        }
    }
}

static int sed_append(char *output, int *length, int capacity,
                      const char *text, size_t count) {
    if (*length + (int)count >= capacity) {
        return -1;
    }
    for (size_t index = 0; index < count; index++) {
        output[(*length)++] = text[index];
    }
    return 0;
}

static int sed_append_replacement(char *output, int *length, int capacity,
                                  const char *replacement, const char *match_start,
                                  const char *match_end) {
    for (size_t index = 0; replacement[index] != 0; index++) {
        char byte = replacement[index];
        if (byte == '&') {
            if (sed_append(output, length, capacity, match_start,
                           (size_t)(match_end - match_start)) != 0) {
                return -1;
            }
        } else if (byte == '\\' && replacement[index + 1] != 0) {
            index++;
            if (sed_append(output, length, capacity, replacement + index, 1) != 0) {
                return -1;
            }
        } else {
            if (sed_append(output, length, capacity, &byte, 1) != 0) {
                return -1;
            }
        }
    }
    return 0;
}

static int sed_substitute_line(const char *line, const char *regex,
                               const char *replacement, int global,
                               char *output, int capacity, int *changed) {
    const char *cursor = line;
    int length = 0;
    *changed = 0;
    for (;;) {
        const char *match_start = 0;
        const char *match_end = 0;
        if (!sed_search(regex, cursor, &match_start, &match_end)) {
            if (sed_append(output, &length, capacity, cursor, strlen(cursor)) != 0) {
                return -1;
            }
            break;
        }
        if (sed_append(output, &length, capacity, cursor,
                       (size_t)(match_start - cursor)) != 0 ||
            sed_append_replacement(output, &length, capacity, replacement,
                                   match_start, match_end) != 0) {
            return -1;
        }
        *changed = 1;
        if (match_end == match_start) {
            if (*match_end == 0) {
                cursor = match_end;
                break;
            }
            if (sed_append(output, &length, capacity, match_end, 1) != 0) {
                return -1;
            }
            cursor = match_end + 1;
        } else {
            cursor = match_end;
        }
        if (!global) {
            if (sed_append(output, &length, capacity, cursor, strlen(cursor)) != 0) {
                return -1;
            }
            break;
        }
        if (*cursor == 0) {
            break;
        }
    }
    if (length >= capacity) {
        return -1;
    }
    output[length] = 0;
    return 0;
}

static int sed_parse_address(char **cursor, struct sed_address *address) {
    char *p = *cursor;
    while (*p == ' ' || *p == '\t') {
        p++;
    }
    if (*p == '$') {
        address->type = 2;
        address->number = 0;
        address->regex = 0;
        *cursor = p + 1;
        return 1;
    }
    if (*p >= '0' && *p <= '9') {
        long number = 0;
        while (*p >= '0' && *p <= '9') {
            number = number * 10 + (long)(*p - '0');
            p++;
        }
        address->type = 1;
        address->number = number;
        address->regex = 0;
        *cursor = p;
        return 1;
    }
    if (*p == '/') {
        p++;
        char *start = p;
        while (*p != 0) {
            if (*p == '\\' && p[1] != 0) {
                p += 2;
                continue;
            }
            if (*p == '/') {
                break;
            }
            p++;
        }
        if (*p != '/') {
            return 0;
        }
        *p = 0;
        address->type = 3;
        address->number = 0;
        address->regex = start;
        *cursor = p + 1;
        return 1;
    }
    address->type = 0;
    address->number = 0;
    address->regex = 0;
    *cursor = p;
    return 1;
}

static char *sed_take_field(char **cursor, char delimiter) {
    char *start = *cursor;
    char *p = start;
    while (*p != 0) {
        if (*p == '\\' && p[1] != 0) {
            p += 2;
            continue;
        }
        if (*p == delimiter) {
            *p = 0;
            *cursor = p + 1;
            return start;
        }
        p++;
    }
    return 0;
}

static int sed_parse_script(char *script, struct sed_command *commands,
                            int maximum, int *command_count) {
    char *cursor = script;
    int count = 0;
    while (*cursor != 0) {
        while (*cursor == ';' || *cursor == '\n' || *cursor == ' ' ||
               *cursor == '\t') {
            cursor++;
        }
        if (*cursor == 0) {
            break;
        }
        if (*cursor == '#') {
            while (*cursor != 0 && *cursor != '\n') {
                cursor++;
            }
            continue;
        }
        if (count >= maximum) {
            return 0;
        }
        struct sed_command *command = &commands[count];
        command->type = 0;
        command->first.type = 0;
        command->first.number = 0;
        command->first.regex = 0;
        command->second.type = 0;
        command->second.number = 0;
        command->second.regex = 0;
        command->has_second = 0;
        command->negate = 0;
        command->active = 0;
        command->regex = 0;
        command->replacement = 0;
        command->global = 0;
        command->print = 0;
        if (!sed_parse_address(&cursor, &command->first)) {
            return 0;
        }
        if (*cursor == ',') {
            cursor++;
            if (command->first.type == 0 ||
                !sed_parse_address(&cursor, &command->second) ||
                command->second.type == 0) {
                return 0;
            }
            command->has_second = 1;
        }
        while (*cursor == ' ' || *cursor == '\t') {
            cursor++;
        }
        if (*cursor == '!') {
            command->negate = 1;
            cursor++;
            while (*cursor == ' ' || *cursor == '\t') {
                cursor++;
            }
        }
        if (*cursor == 0) {
            return 0;
        }
        command->type = *cursor++;
        if (command->type == 's') {
            char delimiter = *cursor++;
            if (delimiter == 0 || delimiter == '\\' || delimiter == '\n') {
                return 0;
            }
            command->regex = sed_take_field(&cursor, delimiter);
            if (command->regex == 0) {
                return 0;
            }
            command->replacement = sed_take_field(&cursor, delimiter);
            if (command->replacement == 0) {
                return 0;
            }
            while (*cursor == 'g' || *cursor == 'p') {
                if (*cursor == 'g') {
                    command->global = 1;
                } else {
                    command->print = 1;
                }
                cursor++;
            }
        } else if (command->type != 'p' && command->type != 'd' &&
                   command->type != 'q') {
            return 0;
        }
        while (*cursor == ' ' || *cursor == '\t') {
            cursor++;
        }
        if (*cursor != 0 && *cursor != ';' && *cursor != '\n') {
            return 0;
        }
        count++;
    }
    *command_count = count;
    return 1;
}

static int sed_add_bytes(char **data, size_t *length, size_t *capacity,
                         const char *bytes, size_t count) {
    if (*length + count > 512 * 1024) {
        return -1;
    }
    if (*length + count > *capacity) {
        size_t next = *capacity ? *capacity : 4096;
        while (next < *length + count) {
            next *= 2;
        }
        char *grown = (char *)realloc(*data, next);
        if (grown == 0) {
            return -1;
        }
        *data = grown;
        *capacity = next;
    }
    for (size_t index = 0; index < count; index++) {
        (*data)[(*length)++] = bytes[index];
    }
    return 0;
}

static int sed_read_stream(int fd, char **data, size_t *length,
                           size_t *capacity) {
    char buffer[256];
    for (;;) {
        ssize_t count = read(fd, buffer, sizeof(buffer));
        if (count < 0) {
            return -1;
        }
        if (count == 0) {
            break;
        }
        if (sed_add_bytes(data, length, capacity, buffer, (size_t)count) != 0) {
            return -1;
        }
    }
    if (*length > 0 && (*data)[*length - 1] != '\n') {
        if (sed_add_bytes(data, length, capacity, "\n", 1) != 0) {
            return -1;
        }
    }
    return 0;
}

static int sed_address_matches(const struct sed_address *address,
                               const char *line, long number, long total) {
    if (address->type == 0) {
        return 1;
    }
    if (address->type == 1) {
        return address->number == number;
    }
    if (address->type == 2) {
        return number == total;
    }
    if (address->type == 3) {
        const char *start = 0;
        const char *end = 0;
        return sed_search(address->regex, line, &start, &end);
    }
    return 0;
}

static int sed_command_selected(struct sed_command *command, const char *line,
                                long number, long total) {
    int selected = 0;
    if (command->has_second) {
        if (!command->active) {
            if (sed_address_matches(&command->first, line, number, total)) {
                selected = 1;
                command->active = 1;
                if (sed_address_matches(&command->second, line, number, total)) {
                    command->active = 0;
                }
            }
        } else {
            selected = 1;
            if (sed_address_matches(&command->second, line, number, total)) {
                command->active = 0;
            }
        }
    } else if (command->first.type == 0 ||
               sed_address_matches(&command->first, line, number, total)) {
        selected = 1;
    }
    return command->negate ? !selected : selected;
}

static int sed_write_line(const char *line) {
    if (write_all(STDOUT_FILENO, line, strlen(line)) != 0 ||
        write_all(STDOUT_FILENO, "\n", 1) != 0) {
        return -1;
    }
    return 0;
}

static int sed_execute(char *data, size_t length, struct sed_command *commands,
                       int command_count, int no_print) {
    char **lines = 0;
    size_t line_count = 0;
    size_t line_capacity = 0;
    char *start = data;
    for (size_t index = 0; index < length; index++) {
        if (data[index] == '\n') {
            data[index] = 0;
            if (line_count >= line_capacity) {
                size_t next = line_capacity ? line_capacity * 2 : 64;
                char **grown = (char **)realloc(lines, next * sizeof(*lines));
                if (grown == 0) {
                    return -1;
                }
                lines = grown;
                line_capacity = next;
            }
            lines[line_count++] = start;
            start = &data[index + 1];
        }
    }
    if (start < data + length) {
        if (line_count >= line_capacity) {
            size_t next = line_capacity ? line_capacity * 2 : 64;
            char **grown = (char **)realloc(lines, next * sizeof(*lines));
            if (grown == 0) {
                return -1;
            }
            lines = grown;
            line_capacity = next;
        }
        lines[line_count++] = start;
    }
    long total = (long)line_count;
    int result = 0;
    for (long number = 1; number <= total; number++) {
        char current[SED_LINE_MAX];
        size_t input_length = strlen(lines[number - 1]);
        if (input_length >= sizeof(current)) {
            input_length = sizeof(current) - 1;
        }
        for (size_t index = 0; index < input_length; index++) {
            current[index] = lines[number - 1][index];
        }
        current[input_length] = 0;
        int deleted = 0;
        int quit = 0;
        for (int command_index = 0; command_index < command_count;
             command_index++) {
            struct sed_command *command = &commands[command_index];
            if (!sed_command_selected(command, current, number, total)) {
                continue;
            }
            if (command->type == 's') {
                char replaced[SED_LINE_MAX];
                int changed = 0;
                if (sed_substitute_line(current, command->regex,
                                        command->replacement, command->global,
                                        replaced, (int)sizeof(replaced),
                                        &changed) != 0) {
                    result = -1;
                    break;
                }
                for (size_t index = 0; replaced[index] != 0; index++) {
                    if (index + 1 >= sizeof(current)) {
                        result = -1;
                        break;
                    }
                    current[index] = replaced[index];
                    current[index + 1] = 0;
                }
                if (result != 0) {
                    break;
                }
                if (command->print && sed_write_line(current) != 0) {
                    result = -1;
                    break;
                }
            } else if (command->type == 'p') {
                if (sed_write_line(current) != 0) {
                    result = -1;
                    break;
                }
            } else if (command->type == 'd') {
                deleted = 1;
                break;
            } else if (command->type == 'q') {
                if (!no_print && sed_write_line(current) != 0) {
                    result = -1;
                    break;
                }
                quit = 1;
                break;
            }
        }
        if (result != 0 || quit) {
            if (quit) {
                break;
            }
            break;
        }
        if (!deleted && !no_print && sed_write_line(current) != 0) {
            result = -1;
            break;
        }
    }
    free(lines);
    return result;
}

static int utility_sed(int argc, char **argv) {
    int no_print = 0;
    int index = 2;
    char *script_parts[16];
    int script_count = 0;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-n") == 0) {
            no_print = 1;
            index++;
            continue;
        }
        if (strcmp(argv[index], "-e") == 0) {
            if (index + 1 >= argc || script_count >= 16) {
                print_text("capax-u: sed failed\n");
                return 1;
            }
            script_parts[script_count++] = argv[index + 1];
            index += 2;
            continue;
        }
        if (strncmp(argv[index], "-e", 2) == 0 && argv[index][2] != 0) {
            if (script_count >= 16) {
                print_text("capax-u: sed failed\n");
                return 1;
            }
            script_parts[script_count++] = argv[index] + 2;
            index++;
            continue;
        }
        print_text("capax-u: sed failed\n");
        return 1;
    }
    if (script_count == 0) {
        if (index >= argc) {
            print_text("capax-u: sed failed\n");
            return 1;
        }
        script_parts[script_count++] = argv[index++];
    }
    char *script = 0;
    size_t script_length = 0;
    size_t script_capacity = 0;
    for (int part = 0; part < script_count; part++) {
        if (sed_add_bytes(&script, &script_length, &script_capacity,
                          script_parts[part], strlen(script_parts[part])) != 0 ||
            (part + 1 < script_count &&
             sed_add_bytes(&script, &script_length, &script_capacity, "\n", 1) != 0)) {
            free(script);
            print_text("capax-u: sed failed\n");
            return 1;
        }
    }
    if (script == 0) {
        script = (char *)malloc(1);
        if (script == 0) {
            print_text("capax-u: sed failed\n");
            return 1;
        }
    }
    script[script_length] = 0;
    struct sed_command commands[SED_MAX_COMMANDS];
    int command_count = 0;
    if (!sed_parse_script(script, commands, SED_MAX_COMMANDS, &command_count)) {
        free(script);
        print_text("capax-u: sed failed\n");
        return 1;
    }
    char *data = 0;
    size_t data_length = 0;
    size_t data_capacity = 0;
    if (index >= argc) {
        if (sed_read_stream(STDIN_FILENO, &data, &data_length, &data_capacity) != 0) {
            free(script);
            free(data);
            print_text("capax-u: sed failed\n");
            return 1;
        }
    } else {
        for (int file_index = index; file_index < argc; file_index++) {
            int file = STDIN_FILENO;
            if (strcmp(argv[file_index], "-") != 0) {
                file = open(argv[file_index], O_RDONLY);
                if (file < 0) {
                    free(script);
                    free(data);
                    print_text("capax-u: sed failed\n");
                    return 1;
                }
            }
            if (sed_read_stream(file, &data, &data_length, &data_capacity) != 0) {
                if (file != STDIN_FILENO) {
                    close(file);
                }
                free(script);
                free(data);
                print_text("capax-u: sed failed\n");
                return 1;
            }
            if (file != STDIN_FILENO) {
                close(file);
            }
        }
    }
    int result = sed_execute(data, data_length, commands, command_count, no_print);
    free(script);
    free(data);
    if (result != 0) {
        print_text("capax-u: sed failed\n");
        return 1;
    }
    return 0;
}

static void full_print_long(long value) {
    char buffer[32];
    int length = 0;
    if (value < 0) {
        buffer[length++] = '-';
        unsigned long magnitude = (unsigned long)(-(value + 1)) + 1UL;
        length = append_decimal(buffer, length, (int)sizeof(buffer), magnitude);
    } else {
        length = append_decimal(buffer, length, (int)sizeof(buffer), (unsigned long)value);
    }
    buffer[length] = 0;
    write_all(STDOUT_FILENO, buffer, (size_t)length);
}

static void full_civil_from_days(long days, int *year, int *month, int *day) {
    days += 719468;
    long era = (days >= 0 ? days : days - 146096) / 146097;
    unsigned long day_of_era = (unsigned long)(days - era * 146097);
    unsigned long year_of_era = (day_of_era - day_of_era / 1460 +
                                 day_of_era / 36524 - day_of_era / 146096) / 365;
    long computed_year = (long)year_of_era + era * 400;
    unsigned long day_of_year = day_of_era - (365 * year_of_era +
                                              year_of_era / 4 - year_of_era / 100);
    unsigned long month_part = (5 * day_of_year + 2) / 153;
    unsigned long computed_day = day_of_year - (153 * month_part + 2) / 5 + 1;
    unsigned long computed_month = month_part + (month_part < 10 ? 3 : (unsigned long)-9);
    computed_year += computed_month <= 2;
    *year = (int)computed_year;
    *month = (int)computed_month;
    *day = (int)computed_day;
}

static int utility_date(int argc, char **argv) {
    int index = 2;
    const char *format = 0;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "-u") == 0 || strcmp(argv[index], "-UTC") == 0) {
            index++;
            continue;
        }
        if (argv[index][0] == '+' && argv[index][1] != 0) {
            format = argv[index] + 1;
            index++;
            continue;
        }
        print_text("capax-u: date failed\n");
        return 1;
    }
    if (index < argc && argv[index][0] == '+' && argv[index][1] != 0) {
        format = argv[index] + 1;
        index++;
    }
    if (index != argc) {
        print_text("capax-u: date failed\n");
        return 1;
    }
    struct timespec now;
    if (clock_gettime(CLOCK_REALTIME, &now) != 0) {
        print_text("capax-u: date failed\n");
        return 1;
    }
    long seconds = (long)now.tv_sec;
    long days = seconds / 86400;
    long day_seconds = seconds % 86400;
    if (day_seconds < 0) {
        day_seconds += 86400;
        days--;
    }
    int year = 1970;
    int month = 1;
    int day = 1;
    full_civil_from_days(days, &year, &month, &day);
    int hour = (int)(day_seconds / 3600);
    int minute = (int)((day_seconds % 3600) / 60);
    int second = (int)(day_seconds % 60);
    char output[256];
    int length = 0;
    if (format == 0) {
        length = append_decimal(output, length, (int)sizeof(output), (unsigned long)year);
        length = append_text(output, length, (int)sizeof(output), "-");
        if (month < 10) length = append_text(output, length, (int)sizeof(output), "0");
        length = append_decimal(output, length, (int)sizeof(output), (unsigned long)month);
        length = append_text(output, length, (int)sizeof(output), "-");
        if (day < 10) length = append_text(output, length, (int)sizeof(output), "0");
        length = append_decimal(output, length, (int)sizeof(output), (unsigned long)day);
        length = append_text(output, length, (int)sizeof(output), " ");
        if (hour < 10) length = append_text(output, length, (int)sizeof(output), "0");
        length = append_decimal(output, length, (int)sizeof(output), (unsigned long)hour);
        length = append_text(output, length, (int)sizeof(output), ":");
        if (minute < 10) length = append_text(output, length, (int)sizeof(output), "0");
        length = append_decimal(output, length, (int)sizeof(output), (unsigned long)minute);
        length = append_text(output, length, (int)sizeof(output), ":");
        if (second < 10) length = append_text(output, length, (int)sizeof(output), "0");
        length = append_decimal(output, length, (int)sizeof(output), (unsigned long)second);
        length = append_text(output, length, (int)sizeof(output), " UTC\n");
    } else {
        for (size_t cursor = 0; format[cursor] != 0; cursor++) {
            if (format[cursor] != '%') {
                length = append_text(output, length, (int)sizeof(output), (char[]){format[cursor], 0});
                continue;
            }
            cursor++;
            char spec = format[cursor];
            if (spec == 0) break;
            if (spec == '%') {
                length = append_text(output, length, (int)sizeof(output), "%");
            } else if (spec == 's') {
                length = append_text(output, length, (int)sizeof(output), "");
                char number[32];
                int digits = append_decimal(number, 0, (int)sizeof(number),
                                             (unsigned long)seconds);
                number[digits] = 0;
                length = append_text(output, length, (int)sizeof(output), number);
            } else if (spec == 'Y' || spec == 'm' || spec == 'd' ||
                       spec == 'H' || spec == 'M' || spec == 'S') {
                int value = 0;
                if (spec == 'Y') value = year;
                else if (spec == 'm') value = month;
                else if (spec == 'd') value = day;
                else if (spec == 'H') value = hour;
                else if (spec == 'M') value = minute;
                else value = second;
                if ((spec == 'm' || spec == 'd' || spec == 'H' ||
                     spec == 'M' || spec == 'S') && value < 10) {
                    length = append_text(output, length, (int)sizeof(output), "0");
                }
                length = append_decimal(output, length, (int)sizeof(output), (unsigned long)value);
            } else {
                length = append_text(output, length, (int)sizeof(output), "%");
                length = append_text(output, length, (int)sizeof(output), (char[]){spec, 0});
            }
        }
        length = append_text(output, length, (int)sizeof(output), "\n");
    }
    return write_all(STDOUT_FILENO, output, (size_t)length) == 0 ? 0 : 1;
}

struct full_expr {
    char **tokens;
    int count;
    int index;
    int failed;
};

static long full_expr_add(struct full_expr *parser);

static long full_expr_primary(struct full_expr *parser) {
    if (parser->index >= parser->count) {
        parser->failed = 1;
        return 0;
    }
    const char *token = parser->tokens[parser->index++];
    if (strcmp(token, "(") == 0) {
        long value = full_expr_add(parser);
        if (parser->index >= parser->count ||
            strcmp(parser->tokens[parser->index], ")") != 0) {
            parser->failed = 1;
            return 0;
        }
        parser->index++;
        return value;
    }
    if (strcmp(token, "-") == 0) {
        return -full_expr_primary(parser);
    }
    if (*token == 0) {
        parser->failed = 1;
        return 0;
    }
    long value = 0;
    for (size_t index = 0; token[index] != 0; index++) {
        if (token[index] < '0' || token[index] > '9') {
            parser->failed = 1;
            return 0;
        }
        value = value * 10 + (token[index] - '0');
    }
    return value;
}

static long full_expr_mul(struct full_expr *parser) {
    long value = full_expr_primary(parser);
    while (!parser->failed && parser->index < parser->count) {
        const char *op = parser->tokens[parser->index];
        if (strcmp(op, "*") != 0 && strcmp(op, "/") != 0 && strcmp(op, "%") != 0) {
            break;
        }
        parser->index++;
        long right = full_expr_primary(parser);
        if (parser->failed) {
            return 0;
        }
        if (op[0] == '*') value *= right;
        else if (op[0] == '/') {
            if (right == 0) {
                parser->failed = 1;
                return 0;
            }
            value /= right;
        } else {
            if (right == 0) {
                parser->failed = 1;
                return 0;
            }
            value %= right;
        }
    }
    return value;
}

static long full_expr_add(struct full_expr *parser) {
    long value = full_expr_mul(parser);
    while (!parser->failed && parser->index < parser->count) {
        const char *op = parser->tokens[parser->index];
        if (strcmp(op, "+") != 0 && strcmp(op, "-") != 0) {
            break;
        }
        parser->index++;
        long right = full_expr_mul(parser);
        if (parser->failed) {
            return 0;
        }
        if (op[0] == '+') value += right;
        else value -= right;
    }
    return value;
}

static long full_expr_compare(struct full_expr *parser) {
    long value = full_expr_add(parser);
    if (parser->failed || parser->index >= parser->count) {
        return value;
    }
    const char *op = parser->tokens[parser->index];
    if (strcmp(op, "=") != 0 && strcmp(op, "!=") != 0 &&
        strcmp(op, "<") != 0 && strcmp(op, ">") != 0 &&
        strcmp(op, "<=") != 0 && strcmp(op, ">=") != 0) {
        return value;
    }
    parser->index++;
    long right = full_expr_add(parser);
    if (parser->failed) {
        return 0;
    }
    if (strcmp(op, "=") == 0) return value == right;
    if (strcmp(op, "!=") == 0) return value != right;
    if (strcmp(op, "<") == 0) return value < right;
    if (strcmp(op, ">") == 0) return value > right;
    if (strcmp(op, "<=") == 0) return value <= right;
    return value >= right;
}

static int utility_expr(int argc, char **argv) {
    if (argc < 3) {
        print_text("capax-u: expr failed\n");
        return 2;
    }
    struct full_expr parser;
    parser.tokens = argv + 2;
    parser.count = argc - 2;
    parser.index = 0;
    parser.failed = 0;
    long value = full_expr_compare(&parser);
    if (parser.failed || parser.index != parser.count) {
        print_text("capax-u: expr failed\n");
        return 2;
    }
    full_print_long(value);
    write_all(STDOUT_FILENO, "\n", 1);
    return value == 0 ? 1 : 0;
}

static int utility_stat(int argc, char **argv) {
    int index = 2;
    const char *format = 0;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-c") == 0 && index + 1 < argc) {
            format = argv[index + 1];
            index += 2;
            continue;
        }
        if (strncmp(argv[index], "-c", 2) == 0 && argv[index][2] != 0) {
            format = argv[index] + 2;
            index++;
            continue;
        }
        print_text("capax-u: stat failed\n");
        return 1;
    }
    if (index + 1 != argc) {
        print_text("capax-u: stat failed\n");
        return 1;
    }
    const char *path = argv[index];
    struct stat info;
    if (stat(path, &info) != 0) {
        print_text("capax-u: stat failed\n");
        return 1;
    }
    char output[512];
    int length = 0;
    if (format != 0) {
        for (size_t cursor = 0; format[cursor] != 0; cursor++) {
            if (format[cursor] != '%') {
                char byte[2] = {format[cursor], 0};
                length = append_text(output, length, (int)sizeof(output), byte);
                continue;
            }
            cursor++;
            char spec = format[cursor];
            if (spec == 0) break;
            if (spec == 'n') {
                length = append_text(output, length, (int)sizeof(output), path);
            } else if (spec == 's') {
                char number[32];
                int digits = append_decimal(number, 0, (int)sizeof(number),
                                             (unsigned long)info.st_size);
                number[digits] = 0;
                length = append_text(output, length, (int)sizeof(output), number);
            } else if (spec == 'F') {
                if ((info.st_mode & S_IFMT) == S_IFDIR) {
                    length = append_text(output, length, (int)sizeof(output), "directory");
                } else if ((info.st_mode & S_IFMT) == S_IFREG) {
                    length = append_text(output, length, (int)sizeof(output), "regular file");
                } else {
                    length = append_text(output, length, (int)sizeof(output), "other");
                }
            } else if (spec == '%') {
                length = append_text(output, length, (int)sizeof(output), "%");
            } else {
                char percent[2] = {'%', 0};
                char unknown[2] = {spec, 0};
                length = append_text(output, length, (int)sizeof(output), percent);
                length = append_text(output, length, (int)sizeof(output), unknown);
            }
        }
        length = append_text(output, length, (int)sizeof(output), "\n");
    } else {
        length = append_text(output, length, (int)sizeof(output), "  File: ");
        length = append_text(output, length, (int)sizeof(output), path);
        length = append_text(output, length, (int)sizeof(output), "\n  Size: ");
        char number[32];
        int digits = append_decimal(number, 0, (int)sizeof(number),
                                     (unsigned long)info.st_size);
        number[digits] = 0;
        length = append_text(output, length, (int)sizeof(output), number);
        length = append_text(output, length, (int)sizeof(output), "\n");
    }
    return write_all(STDOUT_FILENO, output, (size_t)length) == 0 ? 0 : 1;
}

static int full_signal_number(const char *name) {
    if (name == 0 || *name == 0) {
        return -1;
    }
    if (*name >= '0' && *name <= '9') {
        int value = 0;
        for (size_t index = 0; name[index] != 0; index++) {
            if (name[index] < '0' || name[index] > '9') {
                return -1;
            }
            value = value * 10 + (name[index] - '0');
        }
        return value;
    }
    if (strcmp(name, "HUP") == 0) return SIGHUP;
    if (strcmp(name, "INT") == 0) return SIGINT;
    if (strcmp(name, "QUIT") == 0) return SIGQUIT;
    if (strcmp(name, "KILL") == 0) return SIGKILL;
    if (strcmp(name, "TERM") == 0) return SIGTERM;
    if (strcmp(name, "USR1") == 0) return SIGUSR1;
    if (strcmp(name, "USR2") == 0) return SIGUSR2;
    if (strcmp(name, "PIPE") == 0) return SIGPIPE;
    if (strcmp(name, "ALRM") == 0) return SIGALRM;
    if (strcmp(name, "CHLD") == 0) return SIGCHLD;
    if (strcmp(name, "STOP") == 0) return SIGSTOP;
    if (strcmp(name, "CONT") == 0) return SIGCONT;
    return -1;
}

static int utility_kill(int argc, char **argv) {
    int signal_number = SIGTERM;
    int index = 2;
    while (index < argc && argv[index][0] == '-' && argv[index][1] != 0) {
        if (strcmp(argv[index], "--") == 0) {
            index++;
            break;
        }
        if (strcmp(argv[index], "-s") == 0 && index + 1 < argc) {
            signal_number = full_signal_number(argv[index + 1]);
            index += 2;
        } else {
            signal_number = full_signal_number(argv[index] + 1);
            index++;
        }
        if (signal_number < 0) {
            print_text("capax-u: kill failed\n");
            return 1;
        }
    }
    if (index >= argc) {
        print_text("capax-u: kill failed\n");
        return 1;
    }
    int result = 0;
    for (; index < argc; index++) {
        int pid = 0;
        if (parse_decimal(argv[index], &pid) != 0 ||
            kill((pid_t)pid, signal_number) != 0) {
            result = 1;
        }
    }
    if (result != 0) {
        print_text("capax-u: kill failed\n");
    }
    return result;
}

#define FULL_EXEC_IMAGE_LIMIT (128 * 1024)
#define FULL_EXEC_ARGV_LIMIT (7 * 52)

static long full_syscall3(unsigned long number, unsigned long arg0,
                          unsigned long arg1, unsigned long arg2) {
    register unsigned long x8 __asm__("x8") = number;
    register unsigned long x0 __asm__("x0") = arg0;
    register unsigned long x1 __asm__("x1") = arg1;
    register unsigned long x2 __asm__("x2") = arg2;
    __asm__ volatile("svc #0"
                     : "+r"(x0)
                     : "r"(x8), "r"(x1), "r"(x2)
                     : "memory");
    return (long)x0;
}

static int full_exec_add_arg(char *stream, size_t *length, size_t capacity,
                             const char *argument) {
    size_t count = strlen(argument);
    if (*length + count + 1 > capacity) {
        return 0;
    }
    for (size_t index = 0; index < count; index++) {
        stream[*length + index] = argument[index];
    }
    *length += count;
    stream[(*length)++] = 0;
    return 1;
}

/* Attempt to replace the current image with one filesystem ELF. Returns -1
 * when the path cannot be opened, 2 after a visible read/exec failure, and
 * never returns when the kernel accepts the image. */
static int full_exec_image_args(const char *path, const char *argv0,
                                char **args, int arg_count) {
    int file = open(path, O_RDONLY);
    if (file < 0) {
        return -1;
    }
    struct stat info;
    if (fstat(file, &info) != 0 || info.st_size <= 0 ||
        (unsigned long)info.st_size > FULL_EXEC_IMAGE_LIMIT) {
        close(file);
        print_text("capax-u: exec image too large or unreadable\n");
        return 2;
    }
    size_t size = (size_t)info.st_size;
    unsigned char *image_buffer = (unsigned char *)malloc(size);
    if (image_buffer == 0) {
        close(file);
        print_text("capax-u: exec memory\n");
        return 2;
    }
    size_t loaded = 0;
    while (loaded < size) {
        ssize_t got = read(file, image_buffer + loaded, size - loaded);
        if (got <= 0) {
            break;
        }
        loaded += (size_t)got;
    }
    close(file);
    if (loaded != size || size < 4 || image_buffer[0] != 0x7f ||
        image_buffer[1] != 'E' || image_buffer[2] != 'L' ||
        image_buffer[3] != 'F') {
        free(image_buffer);
        print_text("capax-u: exec invalid ELF image\n");
        return 2;
    }
    char stream[FULL_EXEC_ARGV_LIMIT];
    size_t stream_length = 0;
    if (!full_exec_add_arg(stream, &stream_length, sizeof(stream), argv0)) {
        free(image_buffer);
        print_text("capax-u: exec argv too long\n");
        return 2;
    }
    for (int index = 0; index < arg_count; index++) {
        if (!full_exec_add_arg(stream, &stream_length, sizeof(stream), args[index])) {
            free(image_buffer);
            print_text("capax-u: exec argv too long\n");
            return 2;
        }
    }
    long argv_handle = capax_setup_argv(stream, (unsigned long)stream_length);
    if (argv_handle < 0) {
        free(image_buffer);
        print_text("capax-u: exec argv failed\n");
        return 2;
    }
    long result = full_syscall3(0x3d, (unsigned long)image_buffer,
                                (unsigned long)size, (unsigned long)argv_handle);
    capax_release(argv_handle);
    free(image_buffer);
    if (result < 0) {
        print_text("capax-u: exec syscall failed\n");
        return 2;
    }
    return 2;
}

static int full_exec_attempt(const char *path, const char *argv0, int argc,
                             char **argv) {
    return full_exec_image_args(path, argv0, argv + 2, argc - 2);
}

static int full_exec_build_path(char *output, size_t capacity,
                                const char *directory, size_t directory_length,
                                const char *name) {
    size_t name_length = strlen(name);
    if (directory_length == 0) {
        if (name_length + 1 > capacity) {
            return 0;
        }
        for (size_t index = 0; index < name_length; index++) {
            output[index] = name[index];
        }
        output[name_length] = 0;
        return 1;
    }
    if (directory_length + 1 + name_length + 1 > capacity) {
        return 0;
    }
    for (size_t index = 0; index < directory_length; index++) {
        output[index] = directory[index];
    }
    output[directory_length] = '/';
    for (size_t index = 0; index < name_length; index++) {
        output[directory_length + 1 + index] = name[index];
    }
    output[directory_length + 1 + name_length] = 0;
    return 1;
}

static int utility_fs_exec(const char *name, int argc, char **argv) {
    for (const char *cursor = name; *cursor != 0; cursor++) {
        if (*cursor == '/') {
            int result = full_exec_attempt(name, name, argc, argv);
            if (result == -1) {
                print_text("capax-u: exec not found: ");
                print_text(name);
                print_text("\n");
                return 127;
            }
            return result;
        }
    }
    const char *search = getenv("PATH");
    if (search == 0 || *search == 0) {
        search = "/bin";
    }
    const char *cursor = search;
    for (;;) {
        const char *end = cursor;
        while (*end != 0 && *end != ':') {
            end++;
        }
        char candidate[256];
        if (full_exec_build_path(candidate, sizeof(candidate), cursor,
                                 (size_t)(end - cursor), name)) {
            int result = full_exec_attempt(candidate, name, argc, argv);
            if (result == 2) {
                return 2;
            }
        }
        if (*end == 0) {
            break;
        }
        cursor = end + 1;
    }
    return -1;
}

#define FULL_APP_MAX 8
#define FULL_APP_NAME 32
#define FULL_APP_VERSION 16
#define FULL_APP_EXECUTABLE 32
#define FULL_APP_ICON 8
#define FULL_APP_TYPES 96
#define FULL_APP_DESCRIPTION 96
#define FULL_APP_BUNDLE 160

struct full_app {
    char name[FULL_APP_NAME];
    char version[FULL_APP_VERSION];
    char executable[FULL_APP_EXECUTABLE];
    char icon[FULL_APP_ICON];
    char types[FULL_APP_TYPES];
    char description[FULL_APP_DESCRIPTION];
    char bundle[FULL_APP_BUNDLE];
};

static char full_lower(char value) {
    return value >= 'A' && value <= 'Z' ? (char)(value + ('a' - 'A')) : value;
}

static void full_copy_text(char *destination, size_t capacity, const char *source) {
    if (capacity == 0) {
        return;
    }
    size_t index = 0;
    while (source[index] != 0 && index + 1 < capacity) {
        destination[index] = source[index];
        index++;
    }
    destination[index] = 0;
}

static int full_join3(char *output, size_t capacity, const char *left,
                      const char *middle, const char *right) {
    size_t a = strlen(left);
    size_t b = strlen(middle);
    size_t c = strlen(right);
    if (a + b + c + 1 > capacity) {
        return 0;
    }
    for (size_t index = 0; index < a; index++) {
        output[index] = left[index];
    }
    for (size_t index = 0; index < b; index++) {
        output[a + index] = middle[index];
    }
    for (size_t index = 0; index < c; index++) {
        output[a + b + index] = right[index];
    }
    output[a + b + c] = 0;
    return 1;
}

static int full_ends_with_ci(const char *text, const char *suffix) {
    size_t text_length = strlen(text);
    size_t suffix_length = strlen(suffix);
    if (suffix_length > text_length) {
        return 0;
    }
    for (size_t index = 0; index < suffix_length; index++) {
        if (full_lower(text[text_length - suffix_length + index]) !=
            full_lower(suffix[index])) {
            return 0;
        }
    }
    return 1;
}

static int full_file_exists(const char *path) {
    struct stat info;
    return stat(path, &info) == 0;
}

static int full_is_directory(const char *path) {
    struct stat info;
    return stat(path, &info) == 0 && (info.st_mode & S_IFMT) == S_IFDIR;
}

static int full_read_file_text(const char *path, char *buffer, size_t capacity) {
    if (capacity == 0) {
        return -1;
    }
    int file = open(path, O_RDONLY);
    if (file < 0) {
        return -1;
    }
    struct stat info;
    if (fstat(file, &info) != 0 || info.st_size < 0 ||
        (unsigned long)info.st_size >= capacity) {
        close(file);
        return -1;
    }
    size_t expected = (size_t)info.st_size;
    size_t loaded = 0;
    while (loaded < expected) {
        ssize_t got = read(file, buffer + loaded, expected - loaded);
        if (got <= 0) {
            break;
        }
        loaded += (size_t)got;
    }
    close(file);
    if (loaded != expected) {
        return -1;
    }
    buffer[expected] = 0;
    return 0;
}

static char *full_trim(char *text) {
    while (*text == ' ' || *text == '\t' || *text == '\r' || *text == '\n') {
        text++;
    }
    size_t length = strlen(text);
    while (length > 0 &&
           (text[length - 1] == ' ' || text[length - 1] == '\t' ||
            text[length - 1] == '\r' || text[length - 1] == '\n')) {
        text[--length] = 0;
    }
    return text;
}

static void full_default_app_name(const char *bundle, char *name, size_t capacity) {
    const char *start = bundle;
    for (const char *cursor = bundle; *cursor != 0; cursor++) {
        if (*cursor == '/') {
            start = cursor + 1;
        }
    }
    char temporary[128];
    full_copy_text(temporary, sizeof(temporary), start);
    size_t length = strlen(temporary);
    if (length > 4 && full_ends_with_ci(temporary, ".app")) {
        temporary[length - 4] = 0;
    }
    full_copy_text(name, capacity, temporary);
}

static int full_app_parse(const char *bundle, struct full_app *app) {
    memset(app, 0, sizeof(*app));
    full_copy_text(app->bundle, sizeof(app->bundle), bundle);
    full_default_app_name(bundle, app->name, sizeof(app->name));
    char manifest_path[256];
    if (!full_join3(manifest_path, sizeof(manifest_path), bundle,
                    "/Contents/", "Info.capax")) {
        return 0;
    }
    char manifest[2048];
    if (full_read_file_text(manifest_path, manifest, sizeof(manifest)) != 0) {
        return 0;
    }
    char *cursor = manifest;
    while (*cursor != 0) {
        char *line = cursor;
        char *newline = strchr(cursor, '\n');
        if (newline != 0) {
            *newline = 0;
            cursor = newline + 1;
        } else {
            cursor = line + strlen(line);
        }
        char *separator = strchr(line, '=');
        if (separator == 0) {
            continue;
        }
        *separator = 0;
        char *key = full_trim(line);
        char *value = full_trim(separator + 1);
        if (strcmp(key, "name") == 0) {
            full_copy_text(app->name, sizeof(app->name), value);
        } else if (strcmp(key, "version") == 0) {
            full_copy_text(app->version, sizeof(app->version), value);
        } else if (strcmp(key, "executable") == 0) {
            full_copy_text(app->executable, sizeof(app->executable), value);
        } else if (strcmp(key, "icon") == 0) {
            full_copy_text(app->icon, sizeof(app->icon), value);
        } else if (strcmp(key, "types") == 0) {
            full_copy_text(app->types, sizeof(app->types), value);
        } else if (strcmp(key, "description") == 0) {
            full_copy_text(app->description, sizeof(app->description), value);
        }
    }
    if (app->executable[0] == 0) {
        return 0;
    }
    if (app->name[0] == 0) {
        full_default_app_name(bundle, app->name, sizeof(app->name));
    }
    if (app->icon[0] == 0) {
        app->icon[0] = app->name[0] != 0 ? app->name[0] : '?';
        app->icon[1] = 0;
    }
    return 1;
}

static int full_app_compare(const struct full_app *left, const struct full_app *right) {
    const char *a = left->name;
    const char *b = right->name;
    while (*a != 0 && *b != 0) {
        char ca = full_lower(*a);
        char cb = full_lower(*b);
        if (ca != cb) {
            return (int)(unsigned char)ca - (int)(unsigned char)cb;
        }
        a++;
        b++;
    }
    return (int)(unsigned char)full_lower(*a) - (int)(unsigned char)full_lower(*b);
}

static int full_collect_apps(struct full_app *apps, int maximum) {
    DIR *directory = opendir("/Applications");
    if (directory == 0) {
        return 0;
    }
    int count = 0;
    for (;;) {
        struct dirent *entry = readdir(directory);
        if (entry == 0) {
            break;
        }
        if (!full_ends_with_ci(entry->d_name, ".app")) {
            continue;
        }
        char bundle[FULL_APP_BUNDLE];
        if (!full_join3(bundle, sizeof(bundle), "/Applications", "/", entry->d_name)) {
            continue;
        }
        if (count >= maximum) {
            continue;
        }
        if (full_app_parse(bundle, &apps[count])) {
            count++;
        }
    }
    closedir(directory);
    for (int index = 1; index < count; index++) {
        int position = index;
        while (position > 0 &&
               full_app_compare(&apps[position - 1], &apps[position]) > 0) {
            struct full_app temporary = apps[position - 1];
            apps[position - 1] = apps[position];
            apps[position] = temporary;
            position--;
        }
    }
    return count;
}

static int full_app_executable_path(const struct full_app *app, char *output,
                                    size_t capacity) {
    return full_join3(output, capacity, app->bundle, "/Contents/MacOS/",
                      app->executable);
}

static int full_app_accepts_extension(const char *types, const char *extension) {
    const char *cursor = types;
    while (*cursor != 0) {
        while (*cursor == ' ' || *cursor == '\t' || *cursor == ';' || *cursor == ',') {
            cursor++;
        }
        const char *start = cursor;
        while (*cursor != 0 && *cursor != ';' && *cursor != ',') {
            cursor++;
        }
        const char *end = cursor;
        while (end > start && (end[-1] == ' ' || end[-1] == '\t')) {
            end--;
        }
        size_t length = (size_t)(end - start);
        if (length == strlen(extension)) {
            int same = 1;
            for (size_t index = 0; index < length; index++) {
                if (full_lower(start[index]) != full_lower(extension[index])) {
                    same = 0;
                    break;
                }
            }
            if (same) {
                return 1;
            }
        }
    }
    return 0;
}

static int full_file_extension(const char *path, char *extension, size_t capacity) {
    const char *last_slash = strrchr(path, '/');
    const char *dot = strrchr(path, '.');
    if (dot == 0 || (last_slash != 0 && dot < last_slash) || dot[1] == 0) {
        extension[0] = 0;
        return 0;
    }
    size_t length = strlen(dot + 1);
    if (length + 1 > capacity) {
        return 0;
    }
    for (size_t index = 0; index < length; index++) {
        extension[index] = full_lower(dot[1 + index]);
    }
    extension[length] = 0;
    return 1;
}

static int utility_apps(int argc, char **argv) {
    int catalog = argc >= 3 && strcmp(argv[2], "--catalog") == 0;
    struct full_app apps[FULL_APP_MAX];
    int count = full_collect_apps(apps, FULL_APP_MAX);
    if (catalog) {
        print_text("@BEGIN\n");
        for (int index = 0; index < count; index++) {
            if (strchr(apps[index].name, '|') != 0 ||
                strchr(apps[index].bundle, '|') != 0) {
                continue;
            }
            print_text("@APP|");
            print_text(apps[index].name);
            print_text("|");
            print_text(apps[index].bundle);
            print_text("|");
            print_text(apps[index].icon);
            print_text("\n");
        }
        print_text("@END\n");
        return 0;
    }
    if (count == 0) {
        print_text("No applications installed\n");
        return 0;
    }
    print_text("Applications:\n");
    for (int index = 0; index < count; index++) {
        print_text("  ");
        print_text(apps[index].name);
        if (apps[index].version[0] != 0) {
            print_text(" ");
            print_text(apps[index].version);
        }
        if (apps[index].description[0] != 0) {
            print_text(" - ");
            print_text(apps[index].description);
        }
        print_text("\n");
    }
    return 0;
}

static int utility_open(int argc, char **argv) {
    if (argc < 3) {
        print_text("usage: open APPBUNDLE [ARGS...] | open FILE\n");
        return 2;
    }
    const char *target = argv[2];
    struct full_app app;
    char *child_args[16];
    int child_count = 0;
    int bundle = full_ends_with_ci(target, ".app");
    if (bundle) {
        if (!full_app_parse(target, &app)) {
            print_text("capax-u: open: invalid app bundle\n");
            return 2;
        }
        for (int index = 3; index < argc && child_count < 16; index++) {
            child_args[child_count++] = argv[index];
        }
    } else {
        struct stat info;
        if (stat(target, &info) != 0 || (info.st_mode & S_IFMT) == S_IFDIR) {
            print_text("capax-u: open: file not found\n");
            return 2;
        }
        char extension[16];
        if (!full_file_extension(target, extension, sizeof(extension))) {
            print_text("capax-u: open: file has no handler extension\n");
            return 2;
        }
        struct full_app apps[FULL_APP_MAX];
        int count = full_collect_apps(apps, FULL_APP_MAX);
        int found = 0;
        for (int index = 0; index < count; index++) {
            if (full_app_accepts_extension(apps[index].types, extension)) {
                app = apps[index];
                found = 1;
                break;
            }
        }
        if (!found) {
            print_text("capax-u: open: no application for this file type\n");
            return 2;
        }
        child_args[child_count++] = (char *)target;
        for (int index = 3; index < argc && child_count < 16; index++) {
            child_args[child_count++] = argv[index];
        }
    }
    setenv("CAPAX_APP", app.bundle, 1);
    setenv("CAPAX_APP_NAME", app.name, 1);
    setenv("CAPAX_APP_VERSION", app.version, 1);
    char executable_path[256];
    if (!full_app_executable_path(&app, executable_path, sizeof(executable_path))) {
        print_text("capax-u: open: executable path too long\n");
        return 2;
    }
    int result = full_exec_image_args(executable_path, executable_path,
                                      child_args, child_count);
    if (result == -1) {
        print_text("capax-u: open: application executable not found\n");
        return 2;
    }
    return result;
}

static int utility_full(const char *name, int argc, char **argv) {
    if (strcmp(name, "cut") == 0) {
        return utility_cut(argc, argv);
    }
    if (strcmp(name, "uniq") == 0) {
        return utility_uniq(argc, argv);
    }
    if (strcmp(name, "tee") == 0) {
        return utility_tee(argc, argv);
    }
    if (strcmp(name, "find") == 0) {
        return utility_find(argc, argv);
    }
    if (strcmp(name, "xargs") == 0) {
        return utility_xargs(argc, argv);
    }
    if (strcmp(name, "od") == 0) {
        return utility_od(argc, argv);
    }
    if (strcmp(name, "rev") == 0) {
        return utility_rev(argc, argv);
    }
    if (strcmp(name, "tac") == 0) {
        return utility_tac(argc, argv);
    }
    if (strcmp(name, "fold") == 0) {
        return utility_fold(argc, argv);
    }
    if (strcmp(name, "nl") == 0) {
        return utility_nl(argc, argv);
    }
    if (strcmp(name, "paste") == 0) {
        return utility_paste(argc, argv);
    }
    if (strcmp(name, "yes") == 0) {
        return utility_yes(argc, argv);
    }
    if (strcmp(name, "sed") == 0) {
        return utility_sed(argc, argv);
    }
    if (strcmp(name, "date") == 0) {
        return utility_date(argc, argv);
    }
    if (strcmp(name, "expr") == 0) {
        return utility_expr(argc, argv);
    }
    if (strcmp(name, "stat") == 0) {
        return utility_stat(argc, argv);
    }
    if (strcmp(name, "kill") == 0) {
        return utility_kill(argc, argv);
    }
    if (strcmp(name, "apps") == 0) {
        return utility_apps(argc, argv);
    }
    if (strcmp(name, "open") == 0) {
        return utility_open(argc, argv);
    }
    return -1;
}
