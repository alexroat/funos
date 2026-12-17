/* x86_64 scheduler timer vector, first-thread trampoline, and frame entry.
 * Included only by the sched-smoke build; normal/user images do not link it. */

.code64
.section .text, "ax"

.global x86_64_scheduler_start
.type x86_64_scheduler_start, @function
x86_64_scheduler_start:
    mov rsp, rdi
    jmp x86_64_restore_frame

.global x86_64_thread_trampoline
.type x86_64_thread_trampoline, @function
x86_64_thread_trampoline:
    call funos_thread_start
1:
    cli
    hlt
    jmp 1b

.global x86_64_isr_timer
x86_64_isr_timer:
    push 0
    push 0x20
    jmp x86_64_isr_common

.global x86_64_isr_ipi
x86_64_isr_ipi:
    push 0
    push 0x21
    jmp x86_64_isr_common
