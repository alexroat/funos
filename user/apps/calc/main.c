#include <string.h>
#include <unistd.h>

static void say(const char *text) {
    write(1, text, strlen(text));
}

static void print_number(long value) {
    char buffer[32];
    int length = 0;
    unsigned long magnitude;
    if (value < 0) {
        buffer[length++] = '-';
        magnitude = (unsigned long)(-(value + 1)) + 1UL;
    } else {
        magnitude = (unsigned long)value;
    }
    char digits[24];
    int count = 0;
    do {
        digits[count++] = (char)('0' + magnitude % 10);
        magnitude /= 10;
    } while (magnitude != 0);
    while (count > 0) {
        buffer[length++] = digits[--count];
    }
    buffer[length++] = '\n';
    write(1, buffer, (size_t)length);
}

struct parser {
    const char *cursor;
    int failed;
};

static void skip_spaces(struct parser *state) {
    while (*state->cursor == ' ' || *state->cursor == '\t') {
        state->cursor++;
    }
}

static long parse_expression(struct parser *state);

static long parse_primary(struct parser *state) {
    skip_spaces(state);
    if (*state->cursor == '(') {
        state->cursor++;
        long value = parse_expression(state);
        skip_spaces(state);
        if (*state->cursor != ')') {
            state->failed = 1;
            return 0;
        }
        state->cursor++;
        return value;
    }
    if (*state->cursor == '-') {
        state->cursor++;
        return -parse_primary(state);
    }
    if (*state->cursor < '0' || *state->cursor > '9') {
        state->failed = 1;
        return 0;
    }
    long value = 0;
    while (*state->cursor >= '0' && *state->cursor <= '9') {
        value = value * 10 + (*state->cursor - '0');
        state->cursor++;
    }
    return value;
}

static long parse_term(struct parser *state) {
    long value = parse_primary(state);
    while (!state->failed) {
        skip_spaces(state);
        char operation = *state->cursor;
        if (operation != '*' && operation != '/' && operation != '%') {
            break;
        }
        state->cursor++;
        long right = parse_primary(state);
        if (state->failed) {
            return 0;
        }
        if (operation == '*') {
            value *= right;
        } else {
            if (right == 0) {
                state->failed = 1;
                return 0;
            }
            value = operation == '/' ? value / right : value % right;
        }
    }
    return value;
}

static long parse_expression(struct parser *state) {
    long value = parse_term(state);
    while (!state->failed) {
        skip_spaces(state);
        char operation = *state->cursor;
        if (operation != '+' && operation != '-') {
            break;
        }
        state->cursor++;
        long right = parse_term(state);
        if (state->failed) {
            return 0;
        }
        value = operation == '+' ? value + right : value - right;
    }
    return value;
}

int main(void) {
    say("Calculator\n");
    for (;;) {
        say("calc> ");
        char input[256];
        ssize_t count = read(0, input, sizeof(input) - 1);
        if (count <= 0) {
            return 0;
        }
        input[count] = 0;
        while (count > 0 && (input[count - 1] == '\n' || input[count - 1] == '\r')) {
            input[--count] = 0;
        }
        if (strcmp(input, "quit") == 0 || strcmp(input, "exit") == 0) {
            return 0;
        }
        struct parser state;
        state.cursor = input;
        state.failed = 0;
        long value = parse_expression(&state);
        skip_spaces(&state);
        if (state.failed || *state.cursor != 0) {
            say("error\n");
        } else {
            print_number(value);
        }
    }
}
