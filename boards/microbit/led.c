#include "led.h"

#define GPIO 0x50000000
#define TIMER 0x40008000
#define UART 0x40002000
static void send_word(uint32_t value)
{
    for (unsigned i = 0; i < 4; i++, value >>= 8) {
        WORD(UART + 0x11c) = 0;
        WORD(UART + 0x51c) = value & 255;
        while (!WORD(UART + 0x11c)) {}
    }
}

static void render(void)
{
    // Index by the actual three row drivers and nine column sinks; 25..26 are open.
    static const uint8_t pixel_index[3][9] = {
        {20,21,22,23,24,19,18,17,16}, {15,14,13,12,11,10,9,8,7}, {6,5,4,3,2,1,0,25,26}
    };
    WORD(UART + 0x50c) = 24; // UART TX
    WORD(UART + 0x524) = 0x01d7e000; // 115200 baud
    WORD(UART + 0x500) = 4;
    WORD(UART + 8) = 1;
    WORD(GPIO + 0x518) = 0xfff0;
    WORD(TIMER + 0x508) = 3; // 32-bit timer, 1 MHz
    WORD(TIMER + 0x510) = 4;
    WORD(TIMER) = 1;
    send_word(WORD(0xe000ed00));
    send_word(WORD(GPIO + 0x514));
    for (unsigned row = 0; row < 3; row++) {
        uint32_t pins = (1u << (13+row)) | 0x1ff0;
        for (unsigned col = 0; col < 9; col++) {
            unsigned at = pixel_index[row][col];
            if (at >= 25) continue;
            uint32_t p = pixels[at];
            unsigned y = (p >> 11)*8*77 + ((p >> 5)&63)*4*150 + (p&31)*8*29;
            if (y >= 32768) pins &= ~(1u << (4+col));
        }
        WORD(GPIO + 0x504) = pins;
        send_word(WORD(GPIO + 0x504));
        WORD(GPIO + 0x504) = 0x1ff0;
    }
    WORD(TIMER + 0x40) = 1;
    send_word(WORD(TIMER + 0x540));
    const uint32_t reason[] = {0x20026, 0};
    semihost(0x20, reason);
}

__attribute__((section(".vectors"), used))
static const uintptr_t vectors[] = {STACK_TOP, (uintptr_t)render};
