#ifndef CAPAX_STDIO_H
#define CAPAX_STDIO_H

#include <stddef.h>
#include <stdarg.h>

typedef long ssize_t;

#define EOF (-1)

typedef struct capax_file {
    int fd;
    int error;
    int eof;
    int ungetc;
} FILE;

extern FILE *stdin;
extern FILE *stdout;
extern FILE *stderr;

int printf(const char *format, ...);
int fprintf(FILE *stream, const char *format, ...);
int snprintf(char *buffer, size_t size, const char *format, ...);
int vsnprintf(char *buffer, size_t size, const char *format, va_list arguments);
FILE *fopen(const char *path, const char *mode);
int fclose(FILE *stream);
size_t fread(void *pointer, size_t size, size_t count, FILE *stream);
size_t fwrite(const void *pointer, size_t size, size_t count, FILE *stream);
int fflush(FILE *stream);
int fputs(const char *text, FILE *stream);
int fputc(int character, FILE *stream);
int puts(const char *text);
int putchar(int character);
int fgetc(FILE *stream);
char *fgets(char *buffer, int size, FILE *stream);
int ungetc(int character, FILE *stream);
int fseek(FILE *stream, long offset, int whence);
long ftell(FILE *stream);
void rewind(FILE *stream);
int feof(FILE *stream);
int ferror(FILE *stream);
void clearerr(FILE *stream);
void perror(const char *prefix);
ssize_t getline(char **lineptr, size_t *size, FILE *stream);
int rename(const char *old_path, const char *new_path);

#endif
