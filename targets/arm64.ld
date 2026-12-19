/* capax arm64 image, loaded by QEMU virt ELF direct boot at 0x40000000. */
ENTRY(_start)

SECTIONS {
    /* Leave the first 2 MiB of RAM free: QEMU virt places the DTB at the
     * RAM base when it loads an ELF image that does not start there. Real
     * bootloaders pass the DTB pointer explicitly (r2/x0). */
    . = 0x40200000;
    __kernel_start = .;

    .boot : ALIGN(4) {
        KEEP(*(.text.boot))
    }

    .text : ALIGN(4096) {
        __text_start = .;
        *(.text .text.* .ltext .ltext.*)
    }
    __text_end = .;

    .rodata : ALIGN(4096) {
        __rodata_start = .;
        *(.rodata .rodata.* .lrodata .lrodata.*)
        *(.data.rel.ro .data.rel.ro.*)
    }
    __rodata_end = .;

    .data : ALIGN(4096) {
        __data_start = .;
        *(.data .data.* .ldata .ldata.*)
        *(.got .got.*)
    }
    __data_end = .;

    .bss (NOLOAD) : ALIGN(4096) {
        __bss_start = .;
        *(.bss .bss.* .lbss .lbss.*)
        *(COMMON)
        . = ALIGN(16);
        /* 128 KiB boot stack for BootInfo, lazy ObjectState initialization,
         * and the boot self-tests. */
        __stack_bottom = .;
        . += 0x20000;
        __stack_top = .;
        __bss_end = .;
    }

    __kernel_end = .;

    ASSERT(__kernel_end <= 0x40400000, "ARM kernel image exceeds the 2 MiB W^X block")

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
        *(.note*)
        *(.llvm_addrsig)
    }
}
