#ifndef CAPAX_STRING_H
#define CAPAX_STRING_H

#include <stddef.h>

size_t strlen(const char *text);
int strcmp(const char *left, const char *right);
int strncmp(const char *left, const char *right, size_t count);
void *memcpy(void *destination, const void *source, size_t count);
void *memset(void *destination, int value, size_t count);
char *strerror(int errnum);

#endif
