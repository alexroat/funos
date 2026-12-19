/* capax x86_32 boot image.
 *
 * The Multiboot2 header and the QEMU-direct Multiboot1 header both live in
 * .boot and are placed at the first loaded address. The kernel is identity
 * mapped at 1 MiB. M1 uses eager bootstrap mappings only.
 */
OUTPUT_FORMAT(elf32-i386)
OUTPUT_ARCH(i386)
ENTRY(_start)

PHDRS {
    text PT_LOAD FLAGS(7);
}

SECTIONS {
    . = 0x00100000;
    __kernel_start = .;

    .boot : ALIGN(8) {
        KEEP(*(.multiboot2))
        KEEP(*(.multiboot))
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
        . = ALIGN(16);
        /* 128 KiB boot stack, matching arm64. BootInfo and the lazy
         * ObjectState initialization need substantial headroom. */
        __stack_bottom = .;
        . += 0x20000;
        __stack_top = .;
        __bss_end = .;
    } :text

    __kernel_end = .;

    ASSERT(__kernel_end <= 0x00200000, "x86_32 kernel image exceeds the 2 MiB W^X bootstrap window")

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
        *(.note*)
        *(.llvm_addrsig)
    }
}
