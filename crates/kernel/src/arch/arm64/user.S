/* arm64 exception vectors, EL0 entry, and embedded test payloads.
 * This is project code; see docs/adr/0011-user-address-space.md. */

.section .text, "ax"

.balign 2048
.global arm64_vectors
arm64_vectors:
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_irq_entry
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_sync_lower_a64
    .balign 0x80
    b arm64_irq_entry
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
    .balign 0x80
    b arm64_unhandled
.balign 0x800

.global arm64_enter_user
.type arm64_enter_user, %function
arm64_enter_user:
    msr daifset, #0xf
    msr ttbr0_el1, x0
    dsb ish
    tlbi vmalle1
    dsb sy
    isb
    mov x4, x1
    mov x5, x2
    mov x6, x3
    msr spsel, #1
    mov sp, x6
    msr sp_el0, x5
    msr elr_el1, x4
    mov x7, #0x3c0
    msr spsr_el1, x7
    mov x0, xzr
    mov x1, xzr
    mov x2, xzr
    mov x3, xzr
    mov x4, xzr
    mov x5, xzr
    mov x6, xzr
    mov x7, xzr
    mov x8, xzr
    mov x9, xzr
    mov x10, xzr
    mov x11, xzr
    mov x12, xzr
    mov x13, xzr
    mov x14, xzr
    mov x15, xzr
    mov x16, xzr
    mov x17, xzr
    mov x18, xzr
    mov x19, xzr
    mov x20, xzr
    mov x21, xzr
    mov x22, xzr
    mov x23, xzr
    mov x24, xzr
    mov x25, xzr
    mov x26, xzr
    mov x27, xzr
    mov x28, xzr
    mov x29, xzr
    mov x30, xzr
    eret
.size arm64_enter_user, . - arm64_enter_user

.balign 4
.global arm64_unhandled
arm64_unhandled:
    bl arm64_unhandled_dispatch
1:
    wfi
    b 1b

.balign 4
.global arm64_irq_entry
arm64_irq_entry:
    msr daifset, #0xf
    sub sp, sp, #816
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x19, [sp, #144]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]
    str x30, [sp, #240]
    mrs x0, fpcr
    mrs x1, fpsr
    str x0, [sp, #248]
    str x1, [sp, #256]
    mrs x0, elr_el1
    mrs x1, spsr_el1
    mrs x2, sp_el0
    str x0, [sp, #264]
    str x1, [sp, #272]
    str x2, [sp, #280]
    stp q0, q1, [sp, #304]
    stp q2, q3, [sp, #336]
    stp q4, q5, [sp, #368]
    stp q6, q7, [sp, #400]
    stp q8, q9, [sp, #432]
    stp q10, q11, [sp, #464]
    stp q12, q13, [sp, #496]
    stp q14, q15, [sp, #528]
    stp q16, q17, [sp, #560]
    stp q18, q19, [sp, #592]
    stp q20, q21, [sp, #624]
    stp q22, q23, [sp, #656]
    stp q24, q25, [sp, #688]
    stp q26, q27, [sp, #720]
    stp q28, q29, [sp, #752]
    stp q30, q31, [sp, #784]
    mov x0, sp
    bl arm64_irq_dispatch
    mov sp, x0

.global arm64_restore_frame
arm64_restore_frame:
    ldr x0, [sp, #264]
    ldr x1, [sp, #272]
    ldr x2, [sp, #280]
    msr elr_el1, x0
    msr spsr_el1, x1
    msr sp_el0, x2
    ldr x0, [sp, #248]
    ldr x1, [sp, #256]
    msr fpcr, x0
    msr fpsr, x1
    ldp q0, q1, [sp, #304]
    ldp q2, q3, [sp, #336]
    ldp q4, q5, [sp, #368]
    ldp q6, q7, [sp, #400]
    ldp q8, q9, [sp, #432]
    ldp q10, q11, [sp, #464]
    ldp q12, q13, [sp, #496]
    ldp q14, q15, [sp, #528]
    ldp q16, q17, [sp, #560]
    ldp q18, q19, [sp, #592]
    ldp q20, q21, [sp, #624]
    ldp q22, q23, [sp, #656]
    ldp q24, q25, [sp, #688]
    ldp q26, q27, [sp, #720]
    ldp q28, q29, [sp, #752]
    ldp q30, q31, [sp, #784]
    ldp x0, x1, [sp, #0]
    ldp x2, x3, [sp, #16]
    ldp x4, x5, [sp, #32]
    ldp x6, x7, [sp, #48]
    ldp x8, x9, [sp, #64]
    ldp x10, x11, [sp, #80]
    ldp x12, x13, [sp, #96]
    ldp x14, x15, [sp, #112]
    ldp x16, x17, [sp, #128]
    ldp x18, x19, [sp, #144]
    ldp x20, x21, [sp, #160]
    ldp x22, x23, [sp, #176]
    ldp x24, x25, [sp, #192]
    ldp x26, x27, [sp, #208]
    ldp x28, x29, [sp, #224]
    ldr x30, [sp, #240]
    add sp, sp, #816
    eret

.balign 4
arm64_sync_lower_a64:
    msr daifset, #0xf
    sub sp, sp, #816
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x19, [sp, #144]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]
    str x30, [sp, #240]
    mrs x0, fpcr
    mrs x1, fpsr
    str x0, [sp, #248]
    str x1, [sp, #256]
    mrs x0, elr_el1
    mrs x1, spsr_el1
    mrs x2, sp_el0
    str x0, [sp, #264]
    str x1, [sp, #272]
    str x2, [sp, #280]
    stp q0, q1, [sp, #304]
    stp q2, q3, [sp, #336]
    stp q4, q5, [sp, #368]
    stp q6, q7, [sp, #400]
    stp q8, q9, [sp, #432]
    stp q10, q11, [sp, #464]
    stp q12, q13, [sp, #496]
    stp q14, q15, [sp, #528]
    stp q16, q17, [sp, #560]
    stp q18, q19, [sp, #592]
    stp q20, q21, [sp, #624]
    stp q22, q23, [sp, #656]
    stp q24, q25, [sp, #688]
    stp q26, q27, [sp, #720]
    stp q28, q29, [sp, #752]
    stp q30, q31, [sp, #784]
    mov x0, sp
    bl arm64_sync_dispatch
    mov sp, x0
    b arm64_restore_frame

.section .rodata.user_smoke, "a"
.global capax_user_smoke_start
capax_user_smoke_start:
    adr x1, capax_user_smoke_msg
    mov w2, #18
    mov w0, #1
    mov x8, #1
    svc #0
    mov w0, #42
    mov x8, #2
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
    adr x1, capax_user_fault_msg
    mov w2, #27
    mov w0, #1
    mov x8, #1
    svc #0
    adr x0, capax_user_fault_here
    str wzr, [x0]
capax_user_fault_here:
    b .
capax_user_fault_msg:
    .ascii "capax-user: about to fault\n"
.global capax_user_fault_end
capax_user_fault_end:

.section .rodata.user_guard, "a"
.global capax_user_guard_start
capax_user_guard_start:
    adr x1, capax_user_guard_msg
    mov w2, #33
    mov w0, #1
    mov x8, #1
    svc #0
    ldr x0, [sp]
1:
    b 1b
capax_user_guard_msg:
    .ascii "capax-user: about to guard fault\n"
.global capax_user_guard_end
capax_user_guard_end:

.section .rodata.user_badptr, "a"
.global capax_user_badptr_start
capax_user_badptr_start:
    adr x1, capax_user_badptr_msg
    mov w2, #33
    mov w0, #1
    mov x8, #1
    svc #0
    mov x1, sp
    mov x2, #8
    mov x0, #1
    mov x8, #1
    svc #0
    cmn x0, #1
    b.eq 1f
    mov x0, #1
    b 2f
1:
    mov x0, #7
2:
    mov x8, #2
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
    adr x1, capax_user_timer_msg
    mov w2, #23
    mov w0, #1
    mov x8, #1
    svc #0
    movz x0, #0xE100
    movk x0, #0x05F5, lsl #16
1:
    sub sp, sp, #16
    str x0, [sp]
    add sp, sp, #16
    subs x0, x0, #1
    b.ne 1b
    mov w0, #42
    mov x8, #2
    svc #0
2:
    b 2b
capax_user_timer_msg:
    .ascii "capax-user: timer loop\n"
.global capax_user_timer_end
capax_user_timer_end:

.section .rodata.user_ipc, "a"
.balign 4
.global capax_user_ipc_start
capax_user_ipc_start:
    sub sp, sp, #192
    mov x8, #0x10
    svc #0
    mov x19, x0
    tbnz x0, #63, capax_user_ipc_exit
    mov w1, #0x1234
    str w1, [sp, #0]
    mov w1, #3
    str w1, [sp, #4]
    mov w1, #1
    str w1, [sp, #8]
    mov w1, #2
    str w1, [sp, #12]
    mov w1, #3
    str w1, [sp, #16]
    mov x0, x19
    mov x1, sp
    mov x8, #0x13
    svc #0
    cbnz x0, capax_user_ipc_exit
    mov x0, x19
    add x1, sp, #64
    mov x8, #0x14
    svc #0
    cbnz x0, capax_user_ipc_exit
    ldr w1, [sp, #64]
    mov w2, #0x1234
    cmp w1, w2
    b.ne capax_user_ipc_fail
    ldr w1, [sp, #68]
    cmp w1, #3
    b.ne capax_user_ipc_fail
    ldr w1, [sp, #72]
    cmp w1, #1
    b.ne capax_user_ipc_fail
    ldr w1, [sp, #76]
    cmp w1, #2
    b.ne capax_user_ipc_fail
    ldr w1, [sp, #80]
    cmp w1, #3
    b.ne capax_user_ipc_fail
    mov x8, #0x20
    svc #0
    mov x20, x0
    tbnz x0, #63, capax_user_ipc_exit
    mov x0, x20
    mov w1, #5
    mov x8, #0x21
    svc #0
    cbnz x0, capax_user_ipc_exit
    mov x0, x20
    mov w1, #5
    add x2, sp, #128
    mov x8, #0x22
    svc #0
    cbnz x0, capax_user_ipc_exit
    ldr w1, [sp, #128]
    cmp w1, #5
    b.ne capax_user_ipc_fail
    mov x0, x20
    mov x8, #0x12
    svc #0
    cbnz x0, capax_user_ipc_exit
    mov x0, x19
    mov x8, #0x12
    svc #0
    cbnz x0, capax_user_ipc_exit
    adr x1, capax_user_ipc_msg
    mov w2, #19
    mov w0, #1
    mov x8, #1
    svc #0
    mov x0, #42
    mov x8, #2
    svc #0
capax_user_ipc_fail:
    mov x0, #1
capax_user_ipc_exit:
    mov x8, #2
    svc #0
1:
    b 1b
capax_user_ipc_msg:
    .ascii "capax-user: ipc ok\n"
.global capax_user_ipc_end
capax_user_ipc_end:

.section .rodata.user_tlb, "a"
.global capax_user_tlb_start
capax_user_tlb_start:
    sub x19, sp, #4096
    adr x1, capax_user_tlb_msg
    mov w2, #23
    mov w0, #1
    mov x8, #1
    svc #0
1:
    str xzr, [x19]
    b 1b
capax_user_tlb_msg:
    .ascii "capax-user: timer loop\n"
.global capax_user_tlb_end
capax_user_tlb_end:

.section .rodata.smp_ipc, "a"
.balign 4
.global capax_user_smp_ipc_start
capax_user_smp_ipc_start:
    sub sp, sp, #32
    mov x8, #0x20
    svc #0
    mov x19, x0
    tbnz x0, #63, capax_user_smp_ipc_fail
1:
    mov x0, x19
    mov w1, #1
    add x2, sp, #16
    mov x3, #1
    mov x8, #0x22
    svc #0
    cbnz x0, 1b
    ldr w1, [sp, #16]
    cmp w1, #1
    b.ne capax_user_smp_ipc_fail
    adr x1, capax_user_smp_ipc_msg
    mov w2, #23
    mov w0, #1
    mov x8, #1
    svc #0
    mov w0, #42
    mov x8, #2
    svc #0
capax_user_smp_ipc_fail:
    mov w0, #1
    mov x8, #2
    svc #0
2:
    b 2b
capax_user_smp_ipc_msg:
    .ascii "capax-user: smp ipc ok\n"
.global capax_user_smp_ipc_end
capax_user_smp_ipc_end:
