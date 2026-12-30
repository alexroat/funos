ENTRY(_start)
PHDRS {
    text PT_LOAD FLAGS(5);
    data PT_LOAD FLAGS(6);
    tls PT_TLS FLAGS(4);
}
SECTIONS {
    . = 0x0000010000001000;
    .text : { *(.text._start) *(.text .text.* .ltext .ltext.*) } :text
    .rodata : { *(.rodata .rodata.* .lrodata .lrodata.*) } :text
    . = ALIGN(4096);
    .tdata : ALIGN(16) { __tdata_start = .; *(.tdata .tdata.*) __tdata_end = .; } :data :tls
    .tbss (NOLOAD) : ALIGN(16) { __tbss_start = .; *(.tbss .tbss.*) __tbss_end = .; } :data :tls
    .data : ALIGN(4096) { *(.data .data.* .ldata .ldata.*) *(.got .got.*) } :data
    .bss (NOLOAD) : ALIGN(4096) { *(.bss .bss.* .lbss .lbss.*) *(COMMON) } :data
    __tls_size = __tbss_end - __tdata_start;
    ASSERT(__tls_size <= 512, "user TLS block exceeds 512-byte TCB TLS area")
    /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) *(.llvm_addrsig) }
}
