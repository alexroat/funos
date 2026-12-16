/* arm64 scheduler first-thread trampoline and frame entry. */

.section .text, "ax"

.global arm64_scheduler_start
.type arm64_scheduler_start, %function
arm64_scheduler_start:
    msr spsel, #1
    mov sp, x0
    b arm64_restore_frame

.global arm64_thread_trampoline
.type arm64_thread_trampoline, %function
arm64_thread_trampoline:
    bl funos_thread_start_current
1:
    wfi
    b 1b
