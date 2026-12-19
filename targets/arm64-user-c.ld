ENTRY(_start)
PHDRS {
    text PT_LOAD FLAGS(5);
    data PT_LOAD FLAGS(6);
}
SECTIONS {
    . = 0x0000010000001000;
    .text : { *(.text._start) *(.text .text.* .ltext .ltext.*) } :text
    .rodata : { *(.rodata .rodata.* .lrodata .lrodata.*) } :text
    .data : ALIGN(4096) { *(.data .data.* .ldata .ldata.*) *(.got .got.*) } :data
    .bss (NOLOAD) : ALIGN(4096) { *(.bss .bss.* .lbss .lbss.*) *(COMMON) } :data
    /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) *(.llvm_addrsig) }
}
