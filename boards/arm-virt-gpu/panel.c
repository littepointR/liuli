/* Virtio 1.2 MMIO transport, GPU 2D control queue. The guest owns the
 * backing store; QEMU's display surface is updated by transfer and flush. */
#include "panel.h"
#include <stddef.h>

/* GCC can lower aggregate initialization to memset in a freestanding build. */
void *memset(void *dst, int byte, size_t length)
{
    unsigned char *p = dst;
    for (size_t i = 0; i < length; i++) p[i] = (unsigned char)byte;
    return dst;
}

#define VR(off) (*(volatile uint32_t *)(mmio + (off)))
static uintptr_t mmio;
struct descriptor { uint64_t addr; uint32_t size; uint16_t flags, next; };
static struct descriptor desc[8] __attribute__((aligned(16)));
static volatile struct { uint16_t flags, idx, ring[8]; } avail __attribute__((aligned(2)));
static volatile struct { uint16_t flags, idx; struct {uint32_t id, size;} ring[8]; } used
    __attribute__((aligned(4)));
struct header { uint32_t type, flags; uint64_t fence; uint32_t ctx, padding; };
struct rect { uint32_t x, y, w, h; };

static void barrier(void) { __asm__ volatile("dmb sy" ::: "memory"); }
static void address(unsigned reg, const volatile void *p)
{
    VR(reg) = (uintptr_t)p;
    VR(reg + 4) = 0;
}

static uint32_t submit(void *request, unsigned size)
{
    volatile struct header response = {0};
    uint16_t idx = avail.idx;
    desc[0] = (struct descriptor){(uintptr_t)request, size, 1, 1};
    desc[1] = (struct descriptor){(uintptr_t)&response, sizeof(response), 2, 0};
    avail.ring[idx % 8] = 0;
    barrier();
    avail.idx = idx + 1;
    barrier();
    VR(0x50) = 0;
    while (used.idx == idx) {}
    barrier();
    if (used.ring[idx % 8].id != 0 || used.ring[idx % 8].size < sizeof(response)) return 2;
    if (response.type == 0x1100) return 0; // OK_NODATA
    return response.type ? response.type : 7;
}

static uint32_t present_gpu(uint32_t w, uint32_t h, const uint16_t *source, uint32_t *completed)
{
    for (unsigned i = 0; i < 32; i++) {
        mmio = 0x0a000000 + i * 0x200;
        if (VR(0) == 0x74726976 && VR(4) == 2 && VR(8) == 16) break;
        if (i == 31) return 3;
    }
    VR(0x70) = 0;
    VR(0x70) = 3; // ACKNOWLEDGE | DRIVER
    VR(0x14) = 1;
    if (!(VR(0x10) & 1)) return 4;
    VR(0x24) = 0; VR(0x20) = 0;
    VR(0x24) = 1; VR(0x20) = 1; // VIRTIO_F_VERSION_1
    VR(0x70) = 11;
    if (!(VR(0x70) & 8)) return 5;
    VR(0x30) = 0;
    if (VR(0x34) < 8) return 6;
    VR(0x38) = 8;
    address(0x80, desc); address(0x90, &avail); address(0xa0, &used);
    VR(0x44) = 1;
    VR(0x70) = 15; // DRIVER_OK

    uint32_t *backing = (uint32_t *)0x40800000;
    for (unsigned i = 0; i < w*h; i++) {
        uint32_t p = source[i];
        backing[i] = ((p & 0xf800) << 8) | ((p & 0x07e0) << 5) | ((p & 31) << 3);
    }
    const struct rect all = {0, 0, w, h};
    struct { struct header hdr; uint32_t id, format, w, h; }
        create = {{.type=0x101}, 1, 2, w, h}; // B8G8R8X8_UNORM
    struct { struct header hdr; uint32_t id, nr; uint64_t addr; uint32_t length, pad; }
        attach = {{.type=0x106}, 1, 1, (uintptr_t)backing, w*h*4, 0};
    struct { struct header hdr; struct rect rect; uint64_t offset; uint32_t id, pad; }
        transfer = {{.type=0x105}, all, 0, 1, 0};
    struct { struct header hdr; struct rect rect; uint32_t scanout, id; }
        scanout = {{.type=0x103}, all, 0, 1};
    struct { struct header hdr; struct rect rect; uint32_t id, pad; }
        flush = {{.type=0x104}, all, 1, 0};
    struct { void *ptr; unsigned size; } requests[] = {
        {&create,sizeof(create)}, {&attach,sizeof(attach)}, {&transfer,sizeof(transfer)},
        {&scanout,sizeof(scanout)}, {&flush,sizeof(flush)}
    };
    for (unsigned i = 0; i < sizeof(requests)/sizeof(requests[0]); i++) {
        unsigned err = submit(requests[i].ptr, requests[i].size);
        if (err) return err;
        (*completed)++;
    }
    return 0;
}

void present(const struct frame *frame)
{
    uint32_t commands = 0;
    uint32_t error = present_gpu(frame->width, frame->height, frame->pixels, &commands);
    finish(error, commands, frame->width * frame->height * 4);
}
