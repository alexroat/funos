#ifndef CAPAX_PTHREAD_H
#define CAPAX_PTHREAD_H

typedef unsigned long pthread_t;

int pthread_create(pthread_t *thread, const void *attr,
                   void *(*start_routine)(void *), void *arg);
int pthread_join(pthread_t thread, void **retval);
pthread_t pthread_self(void);
void pthread_exit(void *retval) __attribute__((noreturn));

#endif
