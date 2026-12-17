/* x86_32 scheduler timer vector, first-thread trampoline, and frame entry. */

.code32
.section .text, "ax"

.global x86_32_scheduler_start
.type x86_32_scheduler_start, @function
x86_32_scheduler_start:
    mov eax, [esp + 4]
    mov esp, eax
    jmp x86_32_restore_frame

.global x86_32_thread_trampoline
.type x86_32_thread_trampoline, @function
x86_32_thread_trampoline:
    call funos_thread_start_current
1:
    cli
    hlt
    jmp 1b

.global x86_32_isr_timer
x86_32_isr_timer:
    push 0
    push 0x20
    jmp x86_32_isr_common

.global x86_32_isr_ipi
x86_32_isr_ipi:
    push 0
    push 0x21
    jmp x86_32_isr_common
