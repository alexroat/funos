/* capax x86_64 boot image.
 *
 * Multiboot2 is the primary handoff. A PVH ELF note in a PT_NOTE segment lets
 * QEMU direct-boot the same image. The kernel is identity mapped at 1 MiB.
 */
OUTPUT_FORMAT(elf64-x86-64)
OUTPUT_ARCH(i386:x86-64)
ENTRY(_start)

PHDRS {
    text PT_LOAD FLAGS(7);
    note PT_NOTE FLAGS(4);
}

SECTIONS {
    . = 0x00100000;
    __kernel_start = .;

    .boot : ALIGN(8) {
        KEEP(*(.multiboot2))
    } :text

    .text : ALIGN(4096) {
        __text_start = .;
        KEEP(*(.text.boot))
        *(.text .text.* .ltext .ltext.*)
    } :text
    __text_end = .;

    .rodata : ALIGN(4096) {
        __rodata_start = .;
        *(.rodata .rodata.* .lrodata .lrodata.*)
        *(.data.rel.ro .data.rel.ro.*)
    } :text
    __rodata_end = .;

    .note : ALIGN(4) {
        KEEP(*(.note.pvh))
    } :note

    .data : ALIGN(4096) {
        __data_start = .;
        *(.data .data.* .ldata .ldata.*)
        *(.got .got.*)
    } :text
    __data_end = .;

    .bss (NOLOAD) : ALIGN(4096) {
        __bss_start = .;
        *(.bss .bss.* .lbss .lbss.*)
        *(COMMON)
        . = ALIGN(4096);
        /* 128 KiB boot stack. BootInfo and the lazy ObjectState
         * initialization are stack-heavy; 32 KiB overflowed silently once
         * M4a capability-transfer metadata grew ObjectState. */
        __stack_bottom = .;
        . += 0x20000;
        __stack_top = .;
        __bss_end = .;
    } :text

    __kernel_end = .;

    ASSERT(__kernel_end <= 0x00200000, "x86_64 kernel image exceeds the 2 MiB W^X bootstrap window")

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
        *(.llvm_addrsig)
    }
}
