#include "panel.h"

static uint32_t semihost(uint32_t op, const void *arg)
{
    register uint32_t r0 __asm__("r0") = op;
    register const void *r1 __asm__("r1") = arg;
#ifdef __thumb__
    __asm__ volatile("bkpt 0xab" : "+r"(r0) : "r"(r1) : "memory");
#else
    __asm__ volatile("svc 0x123456" : "+r"(r0) : "r"(r1) : "memory");
#endif
    return r0;
}

void finish(uint32_t error, uint32_t completions, uint32_t bytes)
{
    const uint32_t open[] = {(uintptr_t)"done.bin", 5, 8};
    uint32_t handle = semihost(1, open);
    const uint32_t status[] = {error, completions, bytes};
    const uint32_t write[] = {handle, (uintptr_t)status, sizeof(status)};
    semihost(5, write);
    semihost(2, &handle);
    for (;;) __asm__ volatile("wfi");
}

__attribute__((used)) static void render(void)
{
    present((const struct frame *)INPUT);
}
#ifdef __thumb__
__attribute__((section(".vectors"), used))
static const uintptr_t vectors[] = {STACK_TOP, (uintptr_t)render};
#else
#define STRINGIFY_(x) #x
#define STRINGIFY(x) STRINGIFY_(x)
__attribute__((naked, section(".boot"))) void start(void)
{
    __asm__ volatile("ldr sp, =" STRINGIFY(STACK_TOP) "\n b render");
}
#endif
