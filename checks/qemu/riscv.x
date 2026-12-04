/* QEMU loads the ELF segments, including initialized data, directly into DRAM. */
INCLUDE memory.x
ENTRY(_start)
SECTIONS {
  .text : { KEEP(*(.text.init)) *(.text .text.*) } > FLASH
  .rodata : { *(.rodata .rodata.* .srodata .srodata.*) } > FLASH
  .data : { *(.sdata .sdata.* .data .data.* .got .got.*) } > RAM
  .bss (NOLOAD) : { *(.sbss .sbss.* .bss .bss.*) *(COMMON) } > RAM
  _stack_top = ORIGIN(RAM) + LENGTH(RAM);
  ASSERT(_stack_top - . >= 65536, "insufficient RISC-V stack")
  /DISCARD/ : { *(.eh_frame*) }
}
