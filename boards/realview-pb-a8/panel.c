#include "panel.h"

// RealView PB-A8: PL081 memory-to-memory transfers feed PL111 scanout RAM.
#define DMA 0x10030000u
#define CLCD 0x10020000u
#define SCANOUT 0x01000000u
void present(const struct frame *f)
{
    uint32_t bytes = f->width * f->height * f->bits / 8;
    const void *source = f->pixels;
    unsigned lcd_mode = 6; // RGB565
    if (f->bits == 8) {
        lcd_mode = 3;
        uint8_t *indices = (uint8_t *)0x00800000;
        for (uint32_t i = 0; i < f->width * f->height; i++) {
            uint16_t p = f->pixels[i];
            indices[i] = ((p >> 8) & 0xe0) | ((p >> 6) & 0x1c) | ((p >> 3) & 3);
        }
        for (unsigned i = 0; i < 256; i += 2) {
            uint32_t pair = 0;
            for (unsigned j = 0; j < 2; j++) {
                unsigned idx = i + j;
                unsigned r = idx >> 5, g = (idx >> 2) & 7, b = idx & 3;
                r = (r << 2) | (r >> 1);
                g = (g << 2) | (g >> 1);
                b = (b << 3) | (b << 1) | (b >> 1);
                pair |= (r | g << 5 | b << 10) << (16 * j);
            }
            REG(CLCD, 0x200 + 2*i) = pair;
        }
        source = indices;
    } else if (f->bits == 32) {
        lcd_mode = 5;
        uint32_t *expanded = (uint32_t *)0x00800000;
        for (uint32_t i = 0; i < f->width * f->height; i++) {
            uint16_t p = f->pixels[i];
            expanded[i] = ((p & 0xf800u) << 8) | ((p & 0x07e0u) << 5) | ((p & 31u) << 3);
        }
        source = expanded;
    }
    REG(DMA, 0x30) = 1;
    uint32_t count = 0, offset = 0;
    while (offset < bytes) {
        uint32_t words = (bytes - offset) / 4;
        if (words > 4095) words = 4095;
        REG(DMA, 0x08) = 1;  // clear terminal count before enabling each transfer
        REG(DMA, 0x100) = (uintptr_t)source + offset;
        REG(DMA, 0x104) = SCANOUT + offset;
        REG(DMA, 0x108) = 0;
        REG(DMA, 0x10c) = words | (2u << 18) | (2u << 21) | (3u << 26) | (1u << 31);
        REG(DMA, 0x110) = 1;
        while (!(REG(DMA, 0x14) & 1)) {
            if (REG(DMA, 0x18) & 1) finish(1, count, offset);
        }
        offset += words * 4;
        count++;
    }
    REG(CLCD, 0) = ((f->width / 16) - 1) << 2;
    REG(CLCD, 4) = f->height - 1;
    REG(CLCD, 0x10) = SCANOUT;
    // TFT, enable, power, BGR bit selects a blue least-significant component.
    REG(CLCD, 0x18) = 0x921u | (lcd_mode << 1);
    finish(0, count, offset);
}
