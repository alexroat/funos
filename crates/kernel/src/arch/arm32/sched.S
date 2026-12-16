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

.global arm32_user_task_trampoline
.type arm32_user_task_trampoline, %function
arm32_user_task_trampoline:
    mov r2, r0
    mov r3, r1
    cps #0x1f
    mov sp, r3
    mov lr, #0
    cps #0x13
    mov lr, r2
    mov r4, #0x50
    msr spsr_cxsf, r4
    mov r0, #0
    mov r1, #0
    mov r2, #0
    mov r3, #0
    mov r4, #0
    mov r5, #0
    mov r6, #0
    mov r7, #0
    mov r8, #0
    mov r9, #0
    mov r10, #0
    mov r11, #0
    mov r12, #0
    movs pc, lr
