// MPS2-AN505 peripheral adapter for the production oled foreground loop.
#include <stdint.h>
#include <stddef.h>

extern void SysTick(void);
extern uint32_t _stack_end, _stack_start;
__attribute__((used, section(".vector_table.interrupts")))
void (*const __INTERRUPTS[1])(void) = {0};

static uint32_t semihost(uint32_t op, const void *args) {
    register uint32_t r0 __asm__("r0") = op;
    register const void *r1 __asm__("r1") = args;
    __asm__ volatile("bkpt 0xab" : "+r"(r0) : "r"(r1) : "memory");
    return r0;
}
__attribute__((noreturn)) static void stop(uint32_t status) {
    uint32_t args[] = {0x20026, status};
    semihost(0x20, args);
    for (;;) {}
}
static uint32_t open_file(const char *path, size_t length, uint32_t mode) {
    uint32_t args[] = {(uint32_t)path, mode, length};
    uint32_t file = semihost(1, args);
    if (file == UINT32_MAX) stop(1);
    return file;
}
static uint32_t input, output;
static uint32_t record[3]; // virtual milliseconds, raw B1 level, checkpoint flags
static uint32_t clock_ms, start_tick;
static const uint8_t *pending;
static uint8_t packet[4];
#define CURRENT (*(volatile uint32_t *)0xe000e018)
static void write_bytes(const void *data, uint32_t len) {
    uint32_t args[] = {output, (uint32_t)data, len};
    if (semihost(5, args)) stop(2);
}
static void finish(void) {
    uintptr_t low = (uintptr_t)&_stack_end, top = (uintptr_t)&_stack_start;
    uintptr_t used = low;
    while (used < top && *(volatile uint32_t *)used == 0xcccccccc) used += 4;
    uint32_t stats[] = {3, used - low, top - used};
    write_bytes(stats, sizeof stats);
    if (low == used || semihost(2, &output)) stop(3);
    stop(0);
}
static void next_sample(void) {
    uint32_t args[] = {input, (uint32_t)record, sizeof record};
    uint32_t unread = semihost(6, args);
    if (unread == sizeof record) finish();
    if (unread || record[0] < clock_ms) stop(4);
    while (clock_ms < record[0]) { SysTick(); clock_ms++; }
#ifdef REPLAY_STEPS
    extern volatile uint32_t OLED_STEP;
    OLED_STEP = record[0] | (record[1] << 31);
#endif
    start_tick = CURRENT;
}
void board_init(void) {
    // Trigger a stack-limit fault on overflow even if the painted words are restored.
    __asm__ volatile("msr msplim, %0" :: "r"(&_stack_end) : "memory");
    *(volatile uint32_t *)0xe000e014 = 0xffffff;
    CURRENT = 0;
    *(volatile uint32_t *)0xe000e010 = 5; // free-running core clock, IRQ disabled
    input = open_file("input.bin", 9, 1);
    output = open_file("output.bin", 10, 5);
    next_sample();
}
uint32_t board_button(void) { return record[1]; }
uint8_t oled_connect(void) { return 0x3c; }
void oled_submit(uint8_t address, uint8_t page, uint8_t col, const uint8_t *src, uint32_t len) {
    if (pending || address != 0x3c || page >= 8 || !len || col + len > 128) stop(5);
    packet[0] = 1; packet[1] = page; packet[2] = col; packet[3] = len;
    pending = src;
}
int oled_poll(void) {
    if (!pending) stop(6);
    if ((record[2] & 2) && packet[1] == 2) {
        record[2] &= ~2u;
        return -1;
    }
    write_bytes(packet, 4);
    write_bytes(pending, packet[3]);
    pending = NULL;
    return 1;
}
void oled_abort(void) {
    if (!pending) stop(7);
    pending = NULL;
    uint32_t tag = 4;
    write_bytes(&tag, sizeof tag);
}
void board_wait(void) {
    if (start_tick != UINT32_MAX) {
        uint32_t timing[] = {5, (start_tick - CURRENT) & 0xffffff};
        write_bytes(timing, sizeof timing);
        start_tick = UINT32_MAX;
    }
    if (pending) return;
    if (record[2] & 1) {
        uint32_t checkpoint[] = {2, record[0]};
        write_bytes(checkpoint, sizeof checkpoint);
    }
    next_sample();
}
