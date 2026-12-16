/* funos arm32 image, loaded by QEMU virt ELF direct boot at 0x40000000. */
ENTRY(_start)

SECTIONS {
    /* Leave the first 2 MiB of RAM free: QEMU virt places the DTB at the
     * RAM base when it loads an ELF image that does not start there. Real
     * bootloaders pass the DTB pointer explicitly (r2/x0). */
    . = 0x40200000;

    .boot : ALIGN(4) {
        KEEP(*(.text.boot))
    }

    .text : ALIGN(16) {
        *(.text .text.*)
    }

    .rodata : ALIGN(16) {
        *(.rodata .rodata.*)
        *(.data.rel.ro .data.rel.ro.*)
    }

    .data : ALIGN(16) {
        *(.data .data.*)
        *(.got .got.*)
    }

    .bss (NOLOAD) : ALIGN(16) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __stack_bottom = .;
        . += 0x8000;
        __stack_top = .;
        __bss_end = .;
    }

    __kernel_end = .;

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
        *(.ARM.exidx*)
        *(.ARM.attributes*)
        *(.note*)
        *(.llvm_addrsig)
    }
}
