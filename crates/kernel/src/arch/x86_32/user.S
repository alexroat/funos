/* x86_32 user-mode entry, exception stubs, and embedded test payloads.
 * This is project code; see docs/adr/0011-user-address-space.md. */

.code32
.section .text, "ax"

.global x86_32_load_gdt
.type x86_32_load_gdt, @function
x86_32_load_gdt:
    mov eax, [esp + 4]
    lgdt [eax]
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    .byte 0xea
    .long .Lafter_gdt
    .short 0x08
.Lafter_gdt:
    ret
.size x86_32_load_gdt, . - x86_32_load_gdt

.global x86_32_enter_user
.type x86_32_enter_user, @function
x86_32_enter_user:
    cli
    cld
    mov eax, [esp + 4]
    mov ecx, [esp + 8]
    mov edx, [esp + 12]
    mov cr3, eax
    mov eax, 0x1b
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    push 0x1b
    push edx
    push 0x2
    push 0x23
    push ecx
    iretd
.size x86_32_enter_user, . - x86_32_enter_user

.global x86_32_isr_0
x86_32_isr_0:
    push 0
    push 0
    jmp x86_32_isr_common

.global x86_32_isr_1
x86_32_isr_1:
    push 0
    push 1
    jmp x86_32_isr_common

.global x86_32_isr_2
x86_32_isr_2:
    push 0
    push 2
    jmp x86_32_isr_common

.global x86_32_isr_3
x86_32_isr_3:
    push 0
    push 3
    jmp x86_32_isr_common

.global x86_32_isr_4
x86_32_isr_4:
    push 0
    push 4
    jmp x86_32_isr_common

.global x86_32_isr_5
x86_32_isr_5:
    push 0
    push 5
    jmp x86_32_isr_common

.global x86_32_isr_6
x86_32_isr_6:
    push 0
    push 6
    jmp x86_32_isr_common

.global x86_32_isr_7
x86_32_isr_7:
    push 0
    push 7
    jmp x86_32_isr_common

.global x86_32_isr_8
x86_32_isr_8:
    push 8
    jmp x86_32_isr_common

.global x86_32_isr_9
x86_32_isr_9:
    push 0
    push 9
    jmp x86_32_isr_common

.global x86_32_isr_10
x86_32_isr_10:
    push 10
    jmp x86_32_isr_common

.global x86_32_isr_11
x86_32_isr_11:
    push 11
    jmp x86_32_isr_common

.global x86_32_isr_12
x86_32_isr_12:
    push 12
    jmp x86_32_isr_common

.global x86_32_isr_13
x86_32_isr_13:
    push 13
    jmp x86_32_isr_common

.global x86_32_isr_14
x86_32_isr_14:
    push 14
    jmp x86_32_isr_common

.global x86_32_isr_15
x86_32_isr_15:
    push 0
    push 15
    jmp x86_32_isr_common

.global x86_32_isr_16
x86_32_isr_16:
    push 0
    push 16
    jmp x86_32_isr_common

.global x86_32_isr_17
x86_32_isr_17:
    push 17
    jmp x86_32_isr_common

.global x86_32_isr_18
x86_32_isr_18:
    push 0
    push 18
    jmp x86_32_isr_common

.global x86_32_isr_19
x86_32_isr_19:
    push 0
    push 19
    jmp x86_32_isr_common

.global x86_32_isr_20
x86_32_isr_20:
    push 0
    push 20
    jmp x86_32_isr_common

.global x86_32_isr_21
x86_32_isr_21:
    push 21
    jmp x86_32_isr_common

.global x86_32_isr_22
x86_32_isr_22:
    push 0
    push 22
    jmp x86_32_isr_common

.global x86_32_isr_23
x86_32_isr_23:
    push 0
    push 23
    jmp x86_32_isr_common

.global x86_32_isr_24
x86_32_isr_24:
    push 0
    push 24
    jmp x86_32_isr_common

.global x86_32_isr_25
x86_32_isr_25:
    push 0
    push 25
    jmp x86_32_isr_common

.global x86_32_isr_26
x86_32_isr_26:
    push 0
    push 26
    jmp x86_32_isr_common

.global x86_32_isr_27
x86_32_isr_27:
    push 0
    push 27
    jmp x86_32_isr_common

.global x86_32_isr_28
x86_32_isr_28:
    push 0
    push 28
    jmp x86_32_isr_common

.global x86_32_isr_29
x86_32_isr_29:
    push 29
    jmp x86_32_isr_common

.global x86_32_isr_30
x86_32_isr_30:
    push 30
    jmp x86_32_isr_common

.global x86_32_isr_31
x86_32_isr_31:
    push 0
    push 31
    jmp x86_32_isr_common

.global x86_32_isr_80
x86_32_isr_80:
    push 0
    push 0x80
    jmp x86_32_isr_common

.global x86_32_isr_unhandled
x86_32_isr_unhandled:
    push 0
    push 0xff
    jmp x86_32_isr_common

.global x86_32_isr_common
x86_32_isr_common:
    push eax
    push ecx
    push edx
    push ebx
    push ebp
    push esi
    push edi
    cld
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax

    mov ebp, esp
    mov eax, ebp
    and esp, -16
    sub esp, 12
    push eax
    call x86_32_interrupt_dispatch
    mov esp, eax

.global x86_32_restore_frame
x86_32_restore_frame:
    mov eax, [esp + 40]
    test eax, 3
    jz .Lkernel_segments
    mov ax, 0x1b
    jmp .Lset_segments
.Lkernel_segments:
    mov ax, 0x10
.Lset_segments:
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    pop edi
    pop esi
    pop ebp
    pop ebx
    pop edx
    pop ecx
    pop eax
    add esp, 8
    iretd

.section .rodata.isr_table, "a"
.align 4
.global x86_32_isr_table
x86_32_isr_table:
    .long x86_32_isr_0
    .long x86_32_isr_1
    .long x86_32_isr_2
    .long x86_32_isr_3
    .long x86_32_isr_4
    .long x86_32_isr_5
    .long x86_32_isr_6
    .long x86_32_isr_7
    .long x86_32_isr_8
    .long x86_32_isr_9
    .long x86_32_isr_10
    .long x86_32_isr_11
    .long x86_32_isr_12
    .long x86_32_isr_13
    .long x86_32_isr_14
    .long x86_32_isr_15
    .long x86_32_isr_16
    .long x86_32_isr_17
    .long x86_32_isr_18
    .long x86_32_isr_19
    .long x86_32_isr_20
    .long x86_32_isr_21
    .long x86_32_isr_22
    .long x86_32_isr_23
    .long x86_32_isr_24
    .long x86_32_isr_25
    .long x86_32_isr_26
    .long x86_32_isr_27
    .long x86_32_isr_28
    .long x86_32_isr_29
    .long x86_32_isr_30
    .long x86_32_isr_31

.section .rodata.user_smoke, "a"
.global capax_user_smoke_start
capax_user_smoke_start:
    call capax_user_hello_write
    .ascii "capax-user: hello\n"
capax_user_hello_continue:
    mov ebx, 42
    mov eax, 2
    int 0x80
capax_user_hello_loop:
    jmp capax_user_hello_loop
capax_user_hello_write:
    pop ecx
    mov edx, 18
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_hello_continue
.global capax_user_smoke_end
capax_user_smoke_end:

.section .rodata.user_fault, "a"
.global capax_user_fault_start
capax_user_fault_start:
    call capax_user_fault_write
    .ascii "capax-user: about to fault\n"
capax_user_fault_continue:
    call capax_user_fault_here
capax_user_fault_here:
    pop eax
    mov dword ptr [eax], 0xdeadbeef
capax_user_fault_loop:
    jmp capax_user_fault_loop
capax_user_fault_write:
    pop ecx
    mov edx, 27
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_fault_continue
.global capax_user_fault_end
capax_user_fault_end:

.section .rodata.user_guard, "a"
.global capax_user_guard_start
capax_user_guard_start:
    call capax_user_guard_write
    .ascii "capax-user: about to guard fault\n"
capax_user_guard_continue:
    mov eax, dword ptr [esp]
capax_user_guard_loop:
    jmp capax_user_guard_loop
capax_user_guard_write:
    pop ecx
    mov edx, 33
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_guard_continue
.global capax_user_guard_end
capax_user_guard_end:

.section .rodata.user_badptr, "a"
.global capax_user_badptr_start
capax_user_badptr_start:
    call capax_user_badptr_write
    .ascii "capax-user: about to bad pointer\n"
capax_user_badptr_continue:
    mov ecx, esp
    mov edx, 8
    mov ebx, 1
    mov eax, 1
    int 0x80
    cmp eax, -1
    je 1f
    mov ebx, 1
    jmp 2f
1:
    mov ebx, 7
2:
    mov eax, 2
    int 0x80
3:
    jmp 3b
capax_user_badptr_write:
    pop ecx
    mov edx, 33
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_badptr_continue
.global capax_user_badptr_end
capax_user_badptr_end:

.section .rodata.user_timer, "a"
.global capax_user_timer_start
capax_user_timer_start:
    call capax_user_timer_write
    .ascii "capax-user: timer loop\n"
capax_user_timer_continue:
    mov ecx, 100000000
1:
    sub esp, 4
    mov [esp], eax
    add esp, 4
    dec ecx
    jnz 1b
    mov ebx, 42
    mov eax, 2
    int 0x80
2:
    jmp 2b
capax_user_timer_write:
    pop ecx
    mov edx, 23
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_timer_continue
.global capax_user_timer_end
capax_user_timer_end:

.section .rodata.user_tlb, "a"
.global capax_user_tlb_start
capax_user_tlb_start:
    lea esi, [esp - 4096]
    call capax_user_tlb_write
    .ascii "capax-user: timer loop\n"
capax_user_tlb_continue:
1:
    mov [esi], eax
    jmp 1b
capax_user_tlb_write:
    pop ecx
    mov edx, 23
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_tlb_continue
.global capax_user_tlb_end
capax_user_tlb_end:

.section .rodata.smp_ipc, "a"
.global capax_user_smp_ipc_start
capax_user_smp_ipc_start:
    sub esp, 32
    mov eax, 0x20
    xor ebx, ebx
    int 0x80
    mov [esp], eax
    test eax, eax
    js capax_user_smp_ipc_fail
1:
    mov ebx, [esp]
    mov ecx, 1
    lea edx, [esp + 16]
    mov esi, 1
    mov eax, 0x22
    int 0x80
    test eax, eax
    jnz 1b
    mov eax, [esp + 16]
    cmp eax, 1
    jne capax_user_smp_ipc_fail
    call capax_user_smp_ipc_write
    .ascii "capax-user: smp ipc ok\n"
capax_user_smp_ipc_continue:
    mov ebx, 42
    mov eax, 2
    int 0x80
capax_user_smp_ipc_fail:
    mov ebx, 1
    mov eax, 2
    int 0x80
2:
    jmp 2b
capax_user_smp_ipc_write:
    pop ecx
    mov edx, 23
    mov ebx, 1
    mov eax, 1
    int 0x80
    jmp capax_user_smp_ipc_continue
.global capax_user_smp_ipc_end
capax_user_smp_ipc_end:
