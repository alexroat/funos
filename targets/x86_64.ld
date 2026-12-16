/* funos x86_64 boot image.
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
        KEEP(*(.text.boot))
        *(.text .text.*)
    } :text

    .rodata : ALIGN(4096) {
        *(.rodata .rodata.*)
        *(.data.rel.ro .data.rel.ro.*)
    } :text

    .note : ALIGN(4) {
        KEEP(*(.note.pvh))
    } :note

    .data : ALIGN(4096) {
        *(.data .data.*)
        *(.got .got.*)
    } :text

    .bss (NOLOAD) : ALIGN(4096) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(4096);
        __stack_bottom = .;
        . += 0x8000;
        __stack_top = .;
        __bss_end = .;
    } :text

    __kernel_end = .;

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
        *(.llvm_addrsig)
    }
}
