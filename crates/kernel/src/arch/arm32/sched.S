/* arm32 scheduler first-thread trampoline and frame entry. */

.syntax unified
.arm
.section .text, "ax"

.global arm32_scheduler_start
.type arm32_scheduler_start, %function
arm32_scheduler_start:
    cps #0x12
    ldr sp, =arm32_irq_stack_top
    b arm32_restore_frame

.global arm32_thread_trampoline
.type arm32_thread_trampoline, %function
arm32_thread_trampoline:
    bl funos_thread_start_current
1:
    wfi
    b 1b
