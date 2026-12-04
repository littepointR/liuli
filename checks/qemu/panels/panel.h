/* Interface between the QEMU scanout check and a board display adapter. */
#pragma once
#include <stdint.h>

#define REG(base, offset) (*(volatile uint32_t *)((uintptr_t)(base) + (offset)))
struct frame {
    uint32_t width, height, bits;
    uint16_t pixels[];
};

static inline unsigned luminance(uint16_t p)
{
    unsigned r = (p >> 11) << 3, g = ((p >> 5) & 63) << 2, b = (p & 31) << 3;
    return (77 * r + 150 * g + 29 * b) >> 8;
}

void present(const struct frame *frame);
void finish(uint32_t error, uint32_t completions, uint32_t bytes);
