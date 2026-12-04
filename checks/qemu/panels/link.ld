PHDRS { code PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); }
SECTIONS {
  . = program_base;
  .boot : { KEEP(*(.vectors)) KEEP(*(.boot)) } :code
  .text : { *(.text*) *(.rodata*) } :code
  .bss (NOLOAD) : { *(.bss*) *(COMMON) } :data
  /DISCARD/ : { *(.ARM.exidx*) *(.comment) }
}
