#include <sys/wait.h>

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
    return -1;
}
