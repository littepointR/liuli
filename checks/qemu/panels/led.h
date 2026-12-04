#pragma once
/* The LED replay runner embeds a verified RGB565 patch in guest flash. */
#include <stdint.h>

#define WORD(addr) (*(volatile uint32_t *)(uintptr_t)(addr))
extern const uint16_t pixels[];
static inline void semihost(unsigned op, const void *args)
{
    register unsigned r0 __asm__("r0") = op;
    register const void *r1 __asm__("r1") = args;
    __asm__ volatile("bkpt 0xab" : "+r"(r0) : "r"(r1) : "memory");
}
