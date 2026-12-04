.syntax unified
.thumb
.text
.balign 4
.global helium_fill_blocks
.type helium_fill_blocks,%function
.thumb_func
/* r0 = halfword-aligned destination, r1 = RGB565, r2 = nonzero 8-pixel blocks. */
helium_fill_blocks:
    vdup.16 q0, r1
1:  vstrh.16 q0, [r0], #16
    subs r2, r2, #1
    bne 1b
    bx lr
.size helium_fill_blocks, .-helium_fill_blocks
