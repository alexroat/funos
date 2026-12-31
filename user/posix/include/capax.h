#ifndef CAPAX_H
#define CAPAX_H

#include <stddef.h>

#define CAPAX_CAP_OUTPUT 0x8001u
#define CAPAX_CAP_INPUT 0x8002u
#define CAPAX_CAP_POSIX_REQUEST 0x8003u
#define CAPAX_CAP_POSIX_REPLY 0x8004u
#define CAPAX_CAP_ARGV 0x8005u

long capax_spawn(const char *name, unsigned long cap0, unsigned long cap1,
                 unsigned long cap2, unsigned long cap3);
long capax_wait(long handle);
long capax_release(long handle);
long capax_spawn_caps(const char *name, const unsigned long *caps, unsigned long count);
long capax_setup_argv(const char *stream, unsigned long length);
long capax_fork(void);
long capax_process_pid(long handle);
long capax_process_self(void);
long capax_getpid(void);
long capax_getppid(void);
unsigned long capax_counter(void);
unsigned long capax_counter_freq(void);
long capax_upcall_arm(unsigned long entry, unsigned long link, unsigned long mask);
long capax_upcall_signal(unsigned long handle, unsigned long bits);
void capax_upcall_return(void);
long capax_thread_create(unsigned long entry, unsigned long stack, unsigned long tls);
void capax_thread_exit(int status) __attribute__((noreturn));
long capax_thread_tls_set(unsigned long tls);
long capax_thread_tls_get(void);
long capax_shared_create(long pages);
long capax_shared_map(long handle);
int capax_stdio_is_default(int fd);
int capax_stdio_reset(int fd);

#endif
