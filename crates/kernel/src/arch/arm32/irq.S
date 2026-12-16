/* arm32 IRQ trap entry, context restore, and dedicated IRQ stack.
 * Frames for blocked/preempted kernel threads live on each thread's SVC stack;
 * the IRQ stack is only the transient handler stack and is reset after every
 * return. Register lists use doubled braces because global_asm! consumes one
 * level of brace escaping. */

.syntax unified
.arm
.section .text, "ax"

.balign 4
.global arm32_irq_entry
arm32_irq_entry:
    cpsid i
    cps #0x13
    sub sp, sp, #80
    stmia sp, {{r0-r12}}
    str lr, [sp, #52]
    add r0, sp, #80
    str r0, [sp, #56]
    mov r0, sp
    cps #0x12
    mov r1, lr
    sub r1, r1, #4
    mrs r2, spsr
    str r1, [r0, #60]
    str r2, [r0, #64]
    mov r1, #0
    str r1, [r0, #68]
    str r1, [r0, #72]
    and r3, r2, #0x1f
    cmp r3, #0x10
    bne 1f
    cps #0x1f
    mov r1, sp
    mov r2, lr
    cps #0x12
    str r1, [r0, #72]
    str r2, [r0, #68]
1:
    bl arm32_irq_dispatch
    b arm32_restore_frame

.global arm32_restore_frame
arm32_restore_frame:
    ldr lr, [r0, #60]
    ldr r1, [r0, #64]
    msr spsr_cxsf, r1
    and r2, r1, #0x1f
    cmp r2, #0x10
    bne 1f
    cps #0x1f
    ldr r2, [r0, #72]
    mov sp, r2
    ldr r2, [r0, #68]
    mov lr, r2
    cps #0x13
    b 2f
1:
    cps #0x13
2:
    ldr r1, [r0, #56]
    mov sp, r1
    ldr lr, [r0, #52]
    cps #0x12
    ldmia r0, {{r0-r12}}
    ldr sp, =arm32_irq_stack_top
    movs pc, lr

.section .bss
.balign 16
arm32_irq_stack:
    .skip 16384
.global arm32_irq_stack_top
arm32_irq_stack_top:
