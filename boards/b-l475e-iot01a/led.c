#include "led.h"

/* B-L475E-IOT01A color shield. Each boot holds one row on so screendump
 * checks steady-state output independent of QEMU display refresh scheduling. */
#define PORT(pin) (0x48000000u + ((pin)/16)*0x400)
static void output(unsigned pin)
{
    unsigned shift = 2*(pin%16);
    WORD(PORT(pin)) = (WORD(PORT(pin)) & ~(3u << shift)) | (1u << shift);
}
static void set(unsigned pin, unsigned value)
{
    WORD(PORT(pin) + 0x18) = 1u << (pin%16 + (value ? 0 : 16));
}
static void shift(unsigned value, unsigned bits)
{
    while (bits--) {
        set(4, (value >> bits)&1); // PA4 SIN, PB1 DCK
        set(17, 1); set(17, 0);
    }
}
static void render(void)
{
    const unsigned rows[] = {18,15,2,7,6,5,16,3};
    unsigned row = pixels[64];
    WORD(0x4002104c) |= 7;
    for (unsigned i=0; i<8; i++) { output(rows[i]); set(rows[i], 0); }
    for (unsigned i=0; i<3; i++) output(35+i); // PC3 reset, PC4 latch, PC5 bank
    output(4); output(17);
    set(17, 0); set(35, 1); set(36, 1); set(37, 0);
    for (unsigned i=0; i<24; i++) shift(63, 6); // per-channel current
    set(37, 1);
    for (unsigned x=0; x<8; x++) {
        uint16_t p = pixels[row*8 + (7-x)];
        shift((p&31)*8, 8); shift(((p>>5)&63)*4, 8); shift((p>>11)*8, 8);
    }
    set(36, 0); set(rows[row], 1);
    const uint32_t open_args[] = {(uintptr_t)"ready.bin", 5, 9};
    register uint32_t handle __asm__("r0") = 1;
    register const void *params __asm__("r1") = open_args;
    __asm__ volatile("bkpt 0xab" : "+r"(handle) : "r"(params) : "memory");
    const uint32_t write[] = {handle, (uintptr_t)"RDY1", 4};
    semihost(5, write);
    semihost(2, write);
    for (;;) { set(rows[row], 0); set(rows[row], 1); }
}

__attribute__((section(".vectors"), used))
static const uintptr_t vectors[] = {STACK_TOP, (uintptr_t)render};
