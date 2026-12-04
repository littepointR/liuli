#include "panel.h"

#define SSI 0x40008000u
#define GPIO_C 0x40006000u
#define GPIO_D 0x40007000u
static void spi(uint8_t byte)
{
    while (!(REG(SSI, 0x0c) & 2)) {}
    REG(SSI, 8) = byte;
    while (!(REG(SSI, 0x0c) & 4)) {}
    (void)REG(SSI, 8);
}

void present(const struct frame *f)
{
    REG(GPIO_D, 0x400) = 1;
    REG(GPIO_D, 4) = 1;  // de-select SD, route SSI to OLED
    REG(GPIO_C, 0x400) = 0x80;
    REG(GPIO_C, 0x200) = 0;
    REG(SSI, 0x10) = 2;
    REG(SSI, 0) = 7;
    REG(SSI, 4) = 2;
    spi(0x15); spi(0); spi(63);
    spi(0x75); spi(0); spi(63);
    spi(0xa0); spi(0);
    spi(0xaf);
    REG(GPIO_C, 0x200) = 0x80;  // D/C high for packed pixel data
    for (unsigned i = 0; i < 128 * 64; i += 2)
        spi((luminance(f->pixels[i]) & 0xf0) | (luminance(f->pixels[i + 1]) >> 4));
    finish(0, 0, 0);
}
