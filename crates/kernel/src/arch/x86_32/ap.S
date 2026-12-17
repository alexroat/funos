/* Low-memory x86_32 AP bootstrap. Copied to 0x8000; SIPI vector 0x08. */
.section .text.ap_trampoline, "ax"
.balign 4096
.global x86_32_ap_trampoline_start
x86_32_ap_trampoline_start:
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
x86_32_ap_pm32:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov eax, 1
    cpuid
    shr ebx, 24
    mov ecx, ebx
    mov edx, dword ptr [0x8f30]
    mov esp, dword ptr [edx + ecx*4]
    and esp, -16
    mov eax, ecx
    mov edx, dword ptr [0x8f34]
    jmp edx

    .org 0xf00
x86_32_ap_gdt:
    .long 0, 0
    .long 0x0000ffff, 0x00cf9a00
    .long 0x0000ffff, 0x00cf9200
    .org 0xf20
x86_32_ap_gdt_ptr:
    .word 23
    .long 0x8f00
    .org 0xf30
x86_32_ap_stacks:
    .long 0
    .org 0xf34
x86_32_ap_entry32:
    .long 0
.global x86_32_ap_trampoline_end
x86_32_ap_trampoline_end:

.section .text, "ax"
.code32
.global x86_32_ap_entry
.type x86_32_ap_entry, @function
x86_32_ap_entry:
    sub esp, 12
    push eax
    call x86_32_secondary_entry
1:
    cli
    hlt
    jmp 1b
.size x86_32_ap_entry, . - x86_32_ap_entry
