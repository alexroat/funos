/* arm32 AP bootstrap and PSCI HVC helper. */
.syntax unified
.arm
.arch_extension virt

.section .bss, "aw", %nobits
.balign 16
.global capax_secondary_stacks
capax_secondary_stacks:
    .skip 16384 * 4

.section .text, "ax"
.arm

.global arm32_psci_call
.type arm32_psci_call, %function
arm32_psci_call:
    hvc #0
    bx lr
.size arm32_psci_call, . - arm32_psci_call

.global arm32_secondary_entry
.type arm32_secondary_entry, %function
arm32_secondary_entry:
    cpsid aif
    cps #0x13
    mov r4, r0
    ldr r1, =capax_secondary_stacks
    add r2, r4, #1
    lsl r2, r2, #14
    add sp, r1, r2
    mov r0, r4
    bl arm32_secondary_entry_rust
1:
    wfi
    b 1b
.size arm32_secondary_entry, . - arm32_secondary_entry
