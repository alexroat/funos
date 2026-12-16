/* arm32 exception vectors, user entry, and embedded test payloads.
 * This is project code; see docs/adr/0011-user-address-space.md.
 * Register lists use doubled braces because this file is included by
 * Rust's global_asm!, which consumes one level of brace escaping. */

.syntax unified
.arm
.section .text, "ax"

.balign 32
.global arm32_vectors
arm32_vectors:
    b arm32_unhandled
    b arm32_unhandled
    b arm32_svc_handler
    b arm32_unhandled
    b arm32_data_abort_handler
    b arm32_unhandled
    b arm32_unhandled
    b arm32_unhandled

.global arm32_enter_user
.type arm32_enter_user, %function
arm32_enter_user:
    cpsid aif
    mov r4, r0
    mov r5, r1
    mov r6, r2
    mov r7, r3
    mcr p15, 0, r4, c2, c0, 0
    mov r8, #0
    mcr p15, 0, r8, c8, c7, 0
    dsb
    isb
    cps #0x1f
    mov sp, r6
    cps #0x13
    mov sp, r7
    mov lr, r5
    mov r8, #0xd0
    msr spsr_cxsf, r8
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
.size arm32_enter_user, . - arm32_enter_user

.balign 4
.global arm32_unhandled
arm32_unhandled:
    cps #0x13
    bl arm32_unhandled_dispatch
1:
    b 1b

.balign 4
.global arm32_svc_handler
arm32_svc_handler:
    cpsid aif
    push {{r0-r12, lr}}
    mov r0, sp
    bl arm32_svc_dispatch
    pop {{r0-r12, lr}}
    movs pc, lr

.balign 4
.global arm32_data_abort_handler
arm32_data_abort_handler:
    mov r0, lr
    mrs r1, spsr
    cps #0x13
    bl arm32_data_abort_dispatch
1:
    b 1b

.section .rodata.user_smoke, "a"
.global funos_user_smoke_start
funos_user_smoke_start:
    adr r1, funos_user_smoke_msg
    mov r2, #18
    mov r0, #1
    mov r7, #1
    svc #0
    mov r0, #42
    mov r7, #2
    svc #0
1:
    b 1b
funos_user_smoke_msg:
    .ascii "funos-user: hello\n"
.global funos_user_smoke_end
funos_user_smoke_end:

.section .rodata.user_fault, "a"
.global funos_user_fault_start
funos_user_fault_start:
    adr r1, funos_user_fault_msg
    mov r2, #27
    mov r0, #1
    mov r7, #1
    svc #0
    adr r0, funos_user_fault_here
    str r1, [r0]
funos_user_fault_here:
    b .
funos_user_fault_msg:
    .ascii "funos-user: about to fault\n"
.global funos_user_fault_end
funos_user_fault_end:
