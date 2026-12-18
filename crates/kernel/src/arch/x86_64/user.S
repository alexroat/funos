/* x86_64 user-mode entry, exception stubs, and embedded test payload.
 * This is project code; see docs/adr/0011-user-address-space.md. */

.code64
.section .text, "ax"

.global x86_64_enter_user
.type x86_64_enter_user, @function
x86_64_enter_user:
    cli
    cld
    mov cr3, rdi
    push 0x1b
    push rdx
    push 0x2
    push 0x23
    push rsi
    iretq
.size x86_64_enter_user, . - x86_64_enter_user

.global x86_64_isr_0
x86_64_isr_0:
    push 0
    push 0
    jmp x86_64_isr_common

.global x86_64_isr_1
x86_64_isr_1:
    push 0
    push 1
    jmp x86_64_isr_common

.global x86_64_isr_2
x86_64_isr_2:
    push 0
    push 2
    jmp x86_64_isr_common

.global x86_64_isr_3
x86_64_isr_3:
    push 0
    push 3
    jmp x86_64_isr_common

.global x86_64_isr_4
x86_64_isr_4:
    push 0
    push 4
    jmp x86_64_isr_common

.global x86_64_isr_5
x86_64_isr_5:
    push 0
    push 5
    jmp x86_64_isr_common

.global x86_64_isr_6
x86_64_isr_6:
    push 0
    push 6
    jmp x86_64_isr_common

.global x86_64_isr_7
x86_64_isr_7:
    push 0
    push 7
    jmp x86_64_isr_common

.global x86_64_isr_8
x86_64_isr_8:
    push 8
    jmp x86_64_isr_common

.global x86_64_isr_9
x86_64_isr_9:
    push 0
    push 9
    jmp x86_64_isr_common

.global x86_64_isr_10
x86_64_isr_10:
    push 10
    jmp x86_64_isr_common

.global x86_64_isr_11
x86_64_isr_11:
    push 11
    jmp x86_64_isr_common

.global x86_64_isr_12
x86_64_isr_12:
    push 12
    jmp x86_64_isr_common

.global x86_64_isr_13
x86_64_isr_13:
    push 13
    jmp x86_64_isr_common

.global x86_64_isr_14
x86_64_isr_14:
    push 14
    jmp x86_64_isr_common

.global x86_64_isr_15
x86_64_isr_15:
    push 0
    push 15
    jmp x86_64_isr_common

.global x86_64_isr_16
x86_64_isr_16:
    push 0
    push 16
    jmp x86_64_isr_common

.global x86_64_isr_17
x86_64_isr_17:
    push 17
    jmp x86_64_isr_common

.global x86_64_isr_18
x86_64_isr_18:
    push 0
    push 18
    jmp x86_64_isr_common

.global x86_64_isr_19
x86_64_isr_19:
    push 0
    push 19
    jmp x86_64_isr_common

.global x86_64_isr_20
x86_64_isr_20:
    push 0
    push 20
    jmp x86_64_isr_common

.global x86_64_isr_21
x86_64_isr_21:
    push 21
    jmp x86_64_isr_common

.global x86_64_isr_22
x86_64_isr_22:
    push 0
    push 22
    jmp x86_64_isr_common

.global x86_64_isr_23
x86_64_isr_23:
    push 0
    push 23
    jmp x86_64_isr_common

.global x86_64_isr_24
x86_64_isr_24:
    push 0
    push 24
    jmp x86_64_isr_common

.global x86_64_isr_25
x86_64_isr_25:
    push 0
    push 25
    jmp x86_64_isr_common

.global x86_64_isr_26
x86_64_isr_26:
    push 0
    push 26
    jmp x86_64_isr_common

.global x86_64_isr_27
x86_64_isr_27:
    push 0
    push 27
    jmp x86_64_isr_common

.global x86_64_isr_28
x86_64_isr_28:
    push 0
    push 28
    jmp x86_64_isr_common

.global x86_64_isr_29
x86_64_isr_29:
    push 29
    jmp x86_64_isr_common

.global x86_64_isr_30
x86_64_isr_30:
    push 30
    jmp x86_64_isr_common

.global x86_64_isr_31
x86_64_isr_31:
    push 0
    push 31
    jmp x86_64_isr_common


.global x86_64_isr_pic8
x86_64_isr_pic8:
    push 0
    push 0x28
    jmp x86_64_isr_common

.global x86_64_isr_pic9
x86_64_isr_pic9:
    push 0
    push 0x29
    jmp x86_64_isr_common

.global x86_64_isr_pic10
x86_64_isr_pic10:
    push 0
    push 0x2a
    jmp x86_64_isr_common

.global x86_64_isr_pic11
x86_64_isr_pic11:
    push 0
    push 0x2b
    jmp x86_64_isr_common

.global x86_64_isr_pic12
x86_64_isr_pic12:
    push 0
    push 0x2c
    jmp x86_64_isr_common

.global x86_64_isr_pic13
x86_64_isr_pic13:
    push 0
    push 0x2d
    jmp x86_64_isr_common

.global x86_64_isr_pic14
x86_64_isr_pic14:
    push 0
    push 0x2e
    jmp x86_64_isr_common

.global x86_64_isr_pic15
x86_64_isr_pic15:
    push 0
    push 0x2f
    jmp x86_64_isr_common

.global x86_64_isr_80
x86_64_isr_80:
    push 0
    push 0x80
    jmp x86_64_isr_common

.global x86_64_isr_unhandled
x86_64_isr_unhandled:
    push 0
    push 0xff
    jmp x86_64_isr_common

.global x86_64_isr_common
x86_64_isr_common:
    cld
    push rax
    push rcx
    push rdx
    push rbx
    push rbp
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15

    mov rdi, rsp
    and rsp, -16
    call x86_64_interrupt_dispatch
    mov rsp, rax

.global x86_64_restore_frame
x86_64_restore_frame:
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    pop rdx
    pop rcx
    pop rax
    add rsp, 16
    iretq

.section .rodata.isr_table, "a"
.align 8
.global x86_64_isr_table
x86_64_isr_table:
    .quad x86_64_isr_0
    .quad x86_64_isr_1
    .quad x86_64_isr_2
    .quad x86_64_isr_3
    .quad x86_64_isr_4
    .quad x86_64_isr_5
    .quad x86_64_isr_6
    .quad x86_64_isr_7
    .quad x86_64_isr_8
    .quad x86_64_isr_9
    .quad x86_64_isr_10
    .quad x86_64_isr_11
    .quad x86_64_isr_12
    .quad x86_64_isr_13
    .quad x86_64_isr_14
    .quad x86_64_isr_15
    .quad x86_64_isr_16
    .quad x86_64_isr_17
    .quad x86_64_isr_18
    .quad x86_64_isr_19
    .quad x86_64_isr_20
    .quad x86_64_isr_21
    .quad x86_64_isr_22
    .quad x86_64_isr_23
    .quad x86_64_isr_24
    .quad x86_64_isr_25
    .quad x86_64_isr_26
    .quad x86_64_isr_27
    .quad x86_64_isr_28
    .quad x86_64_isr_29
    .quad x86_64_isr_30
    .quad x86_64_isr_31

.section .rodata.user_smoke, "a"
.global funos_user_smoke_start
funos_user_smoke_start:
    lea rsi, [rip + funos_user_smoke_msg]
    mov edx, 18
    mov edi, 1
    mov eax, 1
    int 0x80
    mov edi, 42
    mov eax, 2
    int 0x80
1:
    jmp 1b
funos_user_smoke_msg:
    .ascii "funos-user: hello\n"
.global funos_user_smoke_end
funos_user_smoke_end:

.section .rodata.user_fault, "a"
.global funos_user_fault_start
funos_user_fault_start:
    lea rsi, [rip + funos_user_fault_msg]
    mov edx, 27
    mov edi, 1
    mov eax, 1
    int 0x80
    lea rax, [rip]
    mov dword ptr [rax], 0xdeadbeef
1:
    jmp 1b
funos_user_fault_msg:
    .ascii "funos-user: about to fault\n"
.global funos_user_fault_end
funos_user_fault_end:

.section .rodata.user_guard, "a"
.global funos_user_guard_start
funos_user_guard_start:
    lea rsi, [rip + funos_user_guard_msg]
    mov edx, 33
    mov edi, 1
    mov eax, 1
    int 0x80
    mov rax, [rsp]
1:
    jmp 1b
funos_user_guard_msg:
    .ascii "funos-user: about to guard fault\n"
.global funos_user_guard_end
funos_user_guard_end:

.section .rodata.user_badptr, "a"
.global funos_user_badptr_start
funos_user_badptr_start:
    lea rsi, [rip + funos_user_badptr_msg]
    mov edx, 33
    mov edi, 1
    mov eax, 1
    int 0x80
    mov rsi, rsp
    mov edx, 8
    mov edi, 1
    mov eax, 1
    int 0x80
    cmp rax, -1
    je 1f
    mov edi, 1
    jmp 2f
1:
    mov edi, 7
2:
    mov eax, 2
    int 0x80
3:
    jmp 3b
funos_user_badptr_msg:
    .ascii "funos-user: about to bad pointer\n"
.global funos_user_badptr_end
funos_user_badptr_end:

.section .rodata.user_timer, "a"
.global funos_user_timer_start
funos_user_timer_start:
    lea rsi, [rip + funos_user_timer_msg]
    mov edx, 23
    mov edi, 1
    mov eax, 1
    int 0x80
    mov ecx, 100000000
1:
    sub rsp, 16
    mov [rsp], rax
    add rsp, 16
    dec ecx
    jnz 1b
    mov edi, 42
    mov eax, 2
    int 0x80
2:
    jmp 2b
funos_user_timer_msg:
    .ascii "funos-user: timer loop\n"
.global funos_user_timer_end
funos_user_timer_end:

.section .rodata.user_tlb, "a"
.global funos_user_tlb_start
funos_user_tlb_start:
    lea r12, [rsp - 4096]
    lea rsi, [rip + funos_user_tlb_msg]
    mov edx, 23
    mov edi, 1
    mov eax, 1
    int 0x80
1:
    mov [r12], rax
    jmp 1b
funos_user_tlb_msg:
    .ascii "funos-user: timer loop\n"
.global funos_user_tlb_end
funos_user_tlb_end:

.section .rodata.smp_ipc, "a"
.global funos_user_smp_ipc_start
funos_user_smp_ipc_start:
    sub rsp, 32
    mov eax, 0x20
    xor edi, edi
    int 0x80
    mov r12, rax
    test rax, rax
    js funos_user_smp_ipc_fail
1:
    mov rdi, r12
    mov esi, 1
    lea rdx, [rsp + 16]
    mov r10d, 1
    mov eax, 0x22
    int 0x80
    test rax, rax
    jnz 1b
    mov eax, dword ptr [rsp + 16]
    cmp eax, 1
    jne funos_user_smp_ipc_fail
    lea rsi, [rip + funos_user_smp_ipc_msg]
    mov edx, 23
    mov edi, 1
    mov eax, 1
    int 0x80
    mov edi, 42
    mov eax, 2
    int 0x80
funos_user_smp_ipc_fail:
    mov edi, 1
    mov eax, 2
    int 0x80
2:
    jmp 2b
funos_user_smp_ipc_msg:
    .ascii "funos-user: smp ipc ok\n"
.global funos_user_smp_ipc_end
funos_user_smp_ipc_end:
