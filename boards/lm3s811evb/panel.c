#include "panel.h"

#define I2C 0x40020000u
static void send_byte(uint8_t byte, unsigned flags)
{
    REG(I2C, 8) = byte;
    REG(I2C, 4) = 1 | flags;  // RUN, optional START/STOP
    while (REG(I2C, 4) & 1) {}
    if (REG(I2C, 4) & 2) finish(2, 0, 0);
}

static void command(uint8_t byte)
{
    send_byte(0x80, 2);
    send_byte(byte, 4);
}

void present(const struct frame *f)
{
    REG(I2C, 0x20) = 0x10;
    REG(I2C, 0) = 0x3d << 1;
    command(0xaf);
    for (unsigned page = 0; page < 2; page++) {
        command(0xb0 | page);
        command(0x12); // First visible SSD0303 column is 36.
        command(0x04);
        send_byte(0x40, 2);
        for (unsigned x = 0; x < 96; x++) {
            uint8_t bits = 0;
            for (unsigned bit = 0; bit < 8; bit++)
                bits |= (luminance(f->pixels[(page * 8 + bit) * 96 + x]) >= 128) << bit;
            send_byte(bits, x == 95 ? 4 : 0);
        }
    }
    finish(0, 0, 0);
}
