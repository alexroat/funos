/* funos x86_32 boot image.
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
        KEEP(*(.text.boot))
        *(.text .text.*)
    } :text

    .rodata : ALIGN(4096) {
        *(.rodata .rodata.*)
        *(.data.rel.ro .data.rel.ro.*)
    } :text

    .data : ALIGN(4096) {
        *(.data .data.*)
        *(.got .got.*)
    } :text

    .bss (NOLOAD) : ALIGN(4096) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __stack_bottom = .;
        . += 0x8000;
        __stack_top = .;
        __bss_end = .;
    } :text

    __kernel_end = .;

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
        *(.note*)
        *(.llvm_addrsig)
    }
}
