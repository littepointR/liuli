/* Cortex-M4 reset for the shared LVGL reference harness. File I/O uses newlib rdimon. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern uint32_t _sidata, _sdata, _edata, _sbss, _ebss;
extern void initialise_monitor_handles(void);
extern int main(int argc, char **argv);

static uintptr_t semihost(uintptr_t op, const void *args) {
    register uintptr_t r0 __asm__("r0") = op;
    register const void *r1 __asm__("r1") = args;
    __asm__ volatile("bkpt 0xab" : "+r"(r0) : "r"(r1) : "cc", "memory");
    return r0;
}

static _Noreturn void stop(uintptr_t status) {
    const uintptr_t reason[] = {0x20026u, status};
    semihost(0x20, reason);
    for (;;) {}
}

_Noreturn void fault(void) {
    semihost(4, "LVGL reference: Cortex-M4 fault\n");
    stop(1);
}

_Noreturn void reset(void) {
    uint32_t *src = &_sidata;
    for (uint32_t *dst = &_sdata; dst < &_edata; ++dst) *dst = *src++;
    for (uint32_t *dst = &_sbss; dst < &_ebss; ++dst) *dst = 0;
    if ((*(volatile uint32_t *)0xe000ed00 >> 4 & 0xfff) != 0xc24) fault();
    initialise_monitor_handles();
    char command[64];
    uintptr_t args[] = {(uintptr_t)command, sizeof(command)};
    if (semihost(0x15, args) || args[1] >= sizeof(command)) stop(2);
    command[args[1]] = '\0';
    char *argv[4] = {0};
    int argc = 0;
    for (char *token = strtok(command, " "); token; token = strtok(NULL, " ")) {
        if (argc == 3) stop(2);
        argv[argc++] = token;
    }
    int result = main(argc, argv);
    fflush(NULL);
    stop((uintptr_t)result);
}
