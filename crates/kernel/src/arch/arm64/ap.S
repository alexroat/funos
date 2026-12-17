/* Minimal arm64 exception vectors for application processors.
 * Entry 5 (current EL, SPx, IRQ) routes local timer interrupts to a Rust
 * handler; all other vectors park in a diagnostic loop. */

.section .text, "ax"

.balign 2048
.global arm64_ap_vectors
arm64_ap_vectors:
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_irq_entry
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled
    .balign 0x80
    b arm64_ap_unhandled

.balign 0x80
.global arm64_ap_irq_entry
arm64_ap_irq_entry:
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
    bl arm64_ap_irq_dispatch
    mov sp, x0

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

arm64_ap_unhandled:
    wfe
    b arm64_ap_unhandled
