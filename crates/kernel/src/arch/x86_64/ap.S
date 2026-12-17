/* Low-memory AP bootstrap for x86_64.
 * Copied to physical 0x8000; SIPI vector 0x08. The AP enters real mode,
 * switches to protected mode and long mode, then jumps to the kernel entry
 * while still using the boot identity page tables. */

.section .text.ap_trampoline, "ax"
.balign 4096
.global x86_64_ap_trampoline_start
x86_64_ap_trampoline_start:
.code16
    cli
    cld
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7000
    .byte 0x66
    lgdt [0x8f20]
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    .byte 0x66, 0xea
    .long 0x00008100
    .word 0x0008

    .org 0x100
.code32
x86_64_ap_pm32:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov eax, cr4
    or eax, 0x620
    mov cr4, eax
    mov eax, cr0
    and eax, 0xfffffffb
    or eax, 0x22
    mov cr0, eax
    mov eax, dword ptr [0x8f30]
    mov cr3, eax
    mov ecx, 0xc0000080
    rdmsr
    or eax, 0x900
    wrmsr
    mov eax, cr0
    or eax, 0x80010000
    mov cr0, eax
    .byte 0xea
    .long 0x00008200
    .word 0x0018

    .org 0x200
.code64
x86_64_ap_lm64:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor ax, ax
    mov fs, ax
    mov gs, ax
    mov eax, 1
    cpuid
    shr ebx, 24
    mov r11d, ebx
    mov rax, qword ptr [0x8f48]
    mov rsp, qword ptr [rax + r11*8]
    and rsp, -16
    mov rdi, r11
    mov rsi, qword ptr [0x8f38]
    mov rax, qword ptr [0x8f40]
    jmp rax

    .org 0xf00
x86_64_ap_gdt:
    .quad 0
    .quad 0x00cf9a000000ffff
    .quad 0x00cf92000000ffff
    .quad 0x00af9a000000ffff
    .org 0xf20
x86_64_ap_gdt_ptr:
    .word 31
    .long 0x8f00
    .org 0xf30
x86_64_ap_boot_pml4:
    .quad 0
    .org 0xf38
x86_64_ap_kernel_root:
    .quad 0
    .org 0xf40
x86_64_ap_entry64:
    .quad 0
    .org 0xf48
x86_64_ap_stacks:
    .quad 0
.global x86_64_ap_trampoline_end
x86_64_ap_trampoline_end:

.section .text, "ax"
.global x86_64_ap_entry
.type x86_64_ap_entry, @function
x86_64_ap_entry:
    mov cr3, rsi
    call x86_64_secondary_entry
1:
    cli
    hlt
    jmp 1b
.size x86_64_ap_entry, . - x86_64_ap_entry

.section .text, "ax"
.global x86_64_load_ap_gdt
.type x86_64_load_ap_gdt, @function
x86_64_load_ap_gdt:
    lgdt [rdi]
    lea rax, [rip + 1f]
    push 0x08
    push rax
    retfq
1:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor ax, ax
    mov fs, ax
    mov gs, ax
    ret
.size x86_64_load_ap_gdt, . - x86_64_load_ap_gdt
