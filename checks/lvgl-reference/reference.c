#include "lvgl.h"
#include "demos/widgets/lv_demo_widgets.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint16_t *frame;
static int width, height;
static lv_indev_data_t pointer;

static void flush(lv_display_t *display, const lv_area_t *area, uint8_t *pixels) {
    const int n = lv_area_get_width(area);
    for (int y = area->y1; y <= area->y2; ++y) {
        memcpy(frame + (size_t)y * width + area->x1, pixels, (size_t)n * 2);
        pixels += n * 2;
    }
    lv_display_flush_ready(display);
}

static void read_pointer(lv_indev_t *device, lv_indev_data_t *data) {
    (void)device;
    *data = pointer;
}

static void advance(unsigned millis) {
    for (unsigned i = 0; i < millis; ++i) {
        lv_tick_inc(1);
        lv_timer_handler();
    }
}

static int capture(const char *name) {
    FILE *out = fopen(name, "wb");
    if (!out) return 1;
    fprintf(out, "P6\n%d %d\n255\n", width, height);
    for (int i = 0; i < width * height; ++i) {
        uint16_t p = frame[i];
        unsigned char rgb[] = {(p >> 11) * 255 / 31, ((p >> 5) & 63) * 255 / 63, (p & 31) * 255 / 31};
        if (fwrite(rgb, 1, 3, out) != 3) { fclose(out); return 1; }
    }
    return fclose(out) != 0;
}

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    width = atoi(argv[1]); height = atoi(argv[2]);
    if (width < 240 || width > 1600 || height < 160 || height > 1200) return 2;
    frame = calloc((size_t)width * height, sizeof(*frame));
    void *band = malloc((size_t)width * 32 * 2);
    if (!frame || !band) return 1;
    lv_init();
    lv_rand_set_seed(42);
    lv_display_t *display = lv_display_create(width, height);
    lv_display_set_color_format(display, LV_COLOR_FORMAT_RGB565);
    lv_display_set_buffers(display, band, NULL, width * 32 * 2, LV_DISPLAY_RENDER_MODE_PARTIAL);
    lv_display_set_flush_cb(display, flush);
    lv_indev_t *device = lv_indev_create();
    lv_indev_set_type(device, LV_INDEV_TYPE_POINTER);
    lv_indev_set_read_cb(device, read_pointer);
    lv_demo_widgets();
    advance(100);
    lv_obj_t *tabs = lv_obj_get_child(lv_screen_active(), 0);
    lv_obj_t *bar = lv_tabview_get_tab_bar(tabs);
    const char *files[] = {"profile.ppm", "analytics.ppm", "shop.ppm"};
    for (int i = 0; i < 3; ++i) {
        if (i) {
            lv_area_t bounds;
            lv_obj_get_coords(lv_obj_get_child(bar, i), &bounds);
            pointer.point.x = (bounds.x1 + bounds.x2) / 2;
            pointer.point.y = (bounds.y1 + bounds.y2) / 2;
            printf("%u down %d %d\n", (unsigned)lv_tick_get(), (int)pointer.point.x, (int)pointer.point.y);
            pointer.state = LV_INDEV_STATE_PRESSED;
            advance(64);
            printf("%u up %d %d\n", (unsigned)lv_tick_get(), (int)pointer.point.x, (int)pointer.point.y);
            pointer.state = LV_INDEV_STATE_RELEASED;
            advance(640);
        }
        lv_refr_now(display);
        if (lv_tabview_get_tab_active(tabs) != (uint32_t)i || capture(files[i])) return 1;
        printf("%u shot %s\n", (unsigned)lv_tick_get(), files[i]);
    }
    return 0;
}
