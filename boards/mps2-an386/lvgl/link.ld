INCLUDE an386-memory.x
ENTRY(reset)
SECTIONS {
  .vectors ORIGIN(FLASH) : {
    LONG(ORIGIN(RAM) + LENGTH(RAM))
    LONG(reset | 1)
    LONG(fault | 1) LONG(fault | 1) LONG(fault | 1) LONG(fault | 1) LONG(fault | 1)
  } > FLASH
  .text : { *(.text .text.*) *(.rodata .rodata.*) } > FLASH
  .ARM.exidx : { __exidx_start = .; *(.ARM.exidx*) __exidx_end = .; } > FLASH
  .data : ALIGN(8) {
    _sdata = .; *(.data .data.*) . = ALIGN(4); _edata = .;
  } > RAM AT > FLASH
  _sidata = LOADADDR(.data);
  .bss (NOLOAD) : ALIGN(8) {
    _sbss = .; *(.bss .bss.*) *(COMMON) . = ALIGN(8); _ebss = .;
  } > RAM
  end = _ebss;
  /DISCARD/ : { *(.note*) *(.comment) }
}
