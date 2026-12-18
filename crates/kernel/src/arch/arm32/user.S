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
    b arm32_irq_entry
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
    sub sp, sp, #80
    stmia sp, {{r0-r12}}
    // Save the synchronous return state in the scheduler TrapFrame layout:
    // LR_svc/PC, SPSR, SP_svc, USR SP/LR, and the pad word.
    str lr, [sp, #52]
    str lr, [sp, #60]
    mrs r1, spsr
    str r1, [sp, #64]
    add r1, sp, #80
    str r1, [sp, #56]
    cps #0x1f
    mov r1, sp
    mov r2, lr
    cps #0x13
    str r1, [sp, #72]
    str r2, [sp, #68]
    mov r1, #0
    str r1, [sp, #76]
    mov r0, sp
    bl arm32_svc_dispatch
    mov r0, sp
    cps #0x12
    b arm32_restore_frame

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
.global capax_user_smoke_start
capax_user_smoke_start:
    adr r1, capax_user_smoke_msg
    mov r2, #18
    mov r0, #1
    mov r7, #1
    svc #0
    mov r0, #42
    mov r7, #2
    svc #0
1:
    b 1b
capax_user_smoke_msg:
    .ascii "capax-user: hello\n"
.global capax_user_smoke_end
capax_user_smoke_end:

.section .rodata.user_fault, "a"
.global capax_user_fault_start
capax_user_fault_start:
    adr r1, capax_user_fault_msg
    mov r2, #27
    mov r0, #1
    mov r7, #1
    svc #0
    adr r0, capax_user_fault_here
    str r1, [r0]
capax_user_fault_here:
    b .
capax_user_fault_msg:
    .ascii "capax-user: about to fault\n"
.global capax_user_fault_end
capax_user_fault_end:

.section .rodata.user_guard, "a"
.global capax_user_guard_start
capax_user_guard_start:
    adr r1, capax_user_guard_msg
    mov r2, #33
    mov r0, #1
    mov r7, #1
    svc #0
    ldr r0, [sp]
1:
    b 1b
capax_user_guard_msg:
    .ascii "capax-user: about to guard fault\n"
.global capax_user_guard_end
capax_user_guard_end:

.section .rodata.user_badptr, "a"
.global capax_user_badptr_start
capax_user_badptr_start:
    adr r1, capax_user_badptr_msg
    mov r2, #33
    mov r0, #1
    mov r7, #1
    svc #0
    mov r1, sp
    mov r2, #8
    mov r0, #1
    mov r7, #1
    svc #0
    cmn r0, #1
    beq 1f
    mov r0, #1
    b 2f
1:
    mov r0, #7
2:
    mov r7, #2
    svc #0
3:
    b 3b
capax_user_badptr_msg:
    .ascii "capax-user: about to bad pointer\n"
.global capax_user_badptr_end
capax_user_badptr_end:

.section .rodata.user_timer, "a"
.global capax_user_timer_start
capax_user_timer_start:
    sub sp, sp, #16
    adr r1, capax_user_timer_msg
    mov r2, #23
    mov r0, #1
    mov r7, #1
    svc #0
    movw r0, #0xE100
    movt r0, #0x05F5
1:
    sub sp, sp, #4
    str r0, [sp]
    add sp, sp, #4
    subs r0, r0, #1
    bne 1b
    mov r0, #42
    mov r7, #2
    svc #0
2:
    b 2b
capax_user_timer_msg:
    .ascii "capax-user: timer loop\n"
.global capax_user_timer_end
capax_user_timer_end:

.section .rodata.user_tlb, "a"
.global capax_user_tlb_start
capax_user_tlb_start:
    sub r4, sp, #4096
    sub sp, sp, #16
    adr r1, capax_user_tlb_msg
    mov r2, #23
    mov r0, #1
    mov r7, #1
    svc #0
1:
    str r0, [r4]
    b 1b
capax_user_tlb_msg:
    .ascii "capax-user: timer loop\n"
.global capax_user_tlb_end
capax_user_tlb_end:

.section .rodata.smp_ipc, "a"
.global capax_user_smp_ipc_start
capax_user_smp_ipc_start:
    sub sp, sp, #32
    mov r0, #0
    mov r7, #0x20
    svc #0
    mov r5, r0
    tst r0, #0x80000000
    bne capax_user_smp_ipc_fail
1:
    mov r0, r5
    mov r1, #1
    add r2, sp, #16
    mov r3, #1
    mov r7, #0x22
    svc #0
    cmp r0, #0
    bne 1b
    ldr r1, [sp, #16]
    cmp r1, #1
    bne capax_user_smp_ipc_fail
    adr r1, capax_user_smp_ipc_msg
    mov r2, #23
    mov r0, #1
    mov r7, #1
    svc #0
    mov r0, #42
    mov r7, #2
    svc #0
capax_user_smp_ipc_fail:
    mov r0, #1
    mov r7, #2
    svc #0
2:
    b 2b
capax_user_smp_ipc_msg:
    .ascii "capax-user: smp ipc ok\n"
.global capax_user_smp_ipc_end
capax_user_smp_ipc_end:
