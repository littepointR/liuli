/* AN386 ZBT SSRAM1 holds the loaded firmware. ZBT SSRAM2/3 holds data and stack. */
MEMORY {
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM : ORIGIN = 0x20000000, LENGTH = 4M
}
