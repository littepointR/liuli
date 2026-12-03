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
        memcpy(frame + (size_t)y *width + area->x1, pixels, (size_t)n * 2);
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


/* Observe public LVGL state and send pointer samples through the actual input device. */
static lv_obj_t *tabs, *bar;
static lv_display_t *display;
static int fail(const char *condition, int line) {
    fprintf(stderr, "reference failed at line %d: %s (%dx%d, %u ms)\n",
            line, condition, width, height, (unsigned)lv_tick_get());
    return 1;
}
#define CHECK(condition) do { if (!(condition)) return fail(#condition, __LINE__); } while (0)


static lv_obj_t *nth(lv_obj_t *parent, const lv_obj_class_t *type, int *index) {
    if (lv_obj_check_type(parent, type) && (*index)-- == 0)
        return parent;
    for (uint32_t i = 0; i < lv_obj_get_child_count(parent); ++i) {
        lv_obj_t *found = nth(lv_obj_get_child(parent, (int32_t) i), type, index);
        if (found)
            return found;
    }
    return NULL;
}

static lv_obj_t *find(lv_obj_t *parent, const lv_obj_class_t *type, int index) {
    return nth(parent, type, &index);
}

static lv_obj_t *label(lv_obj_t *parent, const char *text) {
    if (lv_obj_check_type(parent, &lv_label_class) && strcmp(lv_label_get_text(parent), text) == 0)
        return parent;
    for (uint32_t i = 0; i < lv_obj_get_child_count(parent); ++i) {
        lv_obj_t *found = label(lv_obj_get_child(parent, (int32_t) i), text);
        if (found)
            return found;
    }
    return NULL;
}

static lv_point_t center(lv_obj_t *o) {
    lv_area_t a;
    lv_obj_get_coords(o, &a);
    return (lv_point_t) {
        (a.x1 + a.x2) / 2, (a.y1 + a.y2) / 2
    };
}

static void input(const char *kind, int x, int y) {
    printf("%u %s %d %d\n", (unsigned)lv_tick_get(), kind, x, y);
    pointer.point = (lv_point_t) {
        x, y
    };
    pointer.state = strcmp(kind, "up") ? LV_INDEV_STATE_PRESSED : LV_INDEV_STATE_RELEASED;
    advance(48);
}

static void tap(int x, int y) {
    input("down", x, y);
    input("up", x, y);
    advance(240);
}

static void tap_obj(lv_obj_t *o) {
    lv_point_t p = center(o);
    tap(p.x, p.y);
}

static void drag(int x, int y, int dx, int dy) {
    input("down", x, y);
    for (int i = 1; i <= 5; ++i)
        input("move", x + dx *i / 5, y + dy *i / 5);
    advance(128);
    input("up", x + dx, y + dy);
    advance(240);
}

static int show(lv_obj_t *obj) {
    lv_area_t a;
    lv_obj_get_coords(bar, &a);
    int top = a.y2 + 8, bottom = height - 12;
    for (int attempt = 0; attempt < 32; ++attempt) {
        lv_point_t p = center(obj);
        if (p.y >= top && p.y <= bottom && lv_obj_is_visible(obj))
            return 1;
        int step = (bottom - top) / 3;
        if (p.y > bottom)
            drag(5, bottom - 10, 0, -step);
        else
            drag(5, top + 10, 0, step);
    }
    return 0;
}

static int shot(const char *name, const char *intent) {
    char file[80];
    snprintf(file, sizeof(file), "%s.ppm", name);
    lv_refr_now(display);
    printf("%u shot %s %s\n", (unsigned)lv_tick_get(), name, intent);
    return capture(file) == 0;
}

static int tab(int n) {
    tap_obj(lv_obj_get_child(bar, n));
    advance(480);
    return lv_tabview_get_tab_active(tabs) == (uint32_t) n;
}

static int profile_inputs(lv_obj_t *profile, lv_obj_t *birth) {
    CHECK(lv_tabview_get_tab_active(tabs) == 0 && shot("profile", "page.profile"));
    lv_obj_t *name = find(profile, &lv_textarea_class, 0);
    CHECK(name && birth && show(name));
    tap_obj(name);
    lv_obj_t *kb = find(lv_screen_active(), &lv_keyboard_class, 0);
    CHECK(kb && lv_obj_is_visible(kb) && lv_keyboard_get_textarea(kb) == name);
    CHECK(shot("editing", "editor.active"));
    lv_area_t k;
    lv_obj_get_content_coords(kb, &k);
    /* First letter q occupies the second button of the first row; bottom left hides the keyboard. */
    tap(k.x1 + lv_area_get_width(&k) * 7 / 52, k.y1 + lv_area_get_height(&k) / 8);
    CHECK(strchr(lv_textarea_get_text(name), 'q') && shot("edit-typed", "editor.q-entered"));
    tap(k.x1 + lv_area_get_width(&k) / 16, k.y1 + lv_area_get_height(&k) * 7 / 8);
    CHECK(!lv_obj_is_visible(kb) && shot("edit-closed", "editor.closed"));
    CHECK(show(birth));
    tap_obj(birth);
    lv_obj_t *cal = find(lv_layer_top(), &lv_calendar_class, 0);
    CHECK(cal && lv_obj_is_visible(cal) && shot("birthday", "date.open"));
    lv_obj_t *matrix = lv_calendar_get_btnmatrix(cal);
    int day = 7;
    while (day < 49 && strcmp(lv_buttonmatrix_get_button_text(matrix, day), "15"))
        day++;
    CHECK(day < 49);
    lv_area_t m;
    lv_obj_get_content_coords(matrix, &m);
    tap(m.x1 + lv_area_get_width(&m) * (2 * (day % 7) + 1) / 14,
        m.y1 + lv_area_get_height(&m) * (2 * (day / 7) + 1) / 14);
    CHECK(!find(lv_layer_top(), &lv_calendar_class, 0));
    printf("obs birthday-applied date %s\n", lv_textarea_get_text(birth));
    CHECK(!strncmp(lv_textarea_get_text(birth), "15.", 3) && shot("birthday-applied", "date.day15"));
    return 0;
}

static int analytics_inputs(lv_obj_t *analytics) {
    CHECK(tab(1) && shot("analytics", "page.analytics"));
    lv_obj_t *chart = find(analytics, &lv_chart_class, 1);
    CHECK(chart && show(chart));
    lv_point_t hit = center(chart);
    bool found = false;
    for (int y = 55; y < height - 5 && !found; y += 6) {
        for (int x = width / 3; x < width - 10; x += 6) {
            lv_point_t p = {x, y};
            if (lv_indev_search_obj(lv_screen_active(), &p) == chart) {
                hit = p;
                found = true;
                break;
            }
        }
    }
    CHECK(found);
    input("down", hit.x, hit.y);
    advance(80);
    CHECK(lv_chart_get_pressed_point(chart) < lv_chart_get_point_count(chart));
    printf("obs chart-pressed sample %u\n", (unsigned)lv_chart_get_pressed_point(chart));
    CHECK(shot("chart-pressed", "chart.point-pressed"));
    input("up", hit.x, hit.y);
    advance(200);
    CHECK(lv_chart_get_pressed_point(chart) >= lv_chart_get_point_count(chart));
    CHECK(shot("chart-released", "chart.pointer-released"));
    lv_obj_t *wrapper = lv_obj_get_parent(chart);
    drag(hit.x, hit.y, -width / 5, 0);
    CHECK(lv_obj_get_scroll_x(wrapper) > 0);
    input("down", hit.x, hit.y);
    CHECK(lv_chart_get_pressed_point(chart) < lv_chart_get_point_count(chart));
    printf("obs chart-scrolled sample %u\n", (unsigned)lv_chart_get_pressed_point(chart));
    printf("obs chart-scrolled scroll_x %d\n", (int)lv_obj_get_scroll_x(wrapper));
    CHECK(shot("chart-scrolled", "chart.panned-selected"));
    input("up", hit.x, hit.y);
    input("down", hit.x, hit.y);
    input("move", hit.x - 42, hit.y);
    input("up", hit.x - 42, hit.y);
    advance(160);
    CHECK(lv_chart_get_pressed_point(chart) >= lv_chart_get_point_count(chart) && lv_tabview_get_tab_active(tabs) == 1);
    CHECK(shot("chart-cancelled", "chart.gesture-ended"));
    lv_obj_t *speed_title = label(analytics, "Network Speed");
    CHECK(speed_title);
    lv_obj_t *speed = find(lv_obj_get_parent(speed_title), &lv_scale_class, 0);
    CHECK(speed && show(speed) && shot("meter", "meter.visible"));
    return 0;
}

static int shop_inputs(lv_obj_t *shop, lv_obj_t *notice, bool previous) {
    CHECK(tab(2) && shot("shop", "page.shop"));
    drag(5, height - 30, 0, -height / 4);
    CHECK(notice && show(notice));
    CHECK(lv_obj_get_scroll_y(shop) > 0);
    printf("obs shop-scrolled scroll_y %d\n", (int)lv_obj_get_scroll_y(shop));
    CHECK(shot("shop-scrolled", "shop.notifications-visible"));
    lv_point_t n = center(notice);
    input("down", n.x, n.y);
    CHECK(lv_obj_has_state(notice, LV_STATE_PRESSED) && shot("notice-pressed", "shop.notification-pressed"));
    input("move", n.x, n.y - 40);
    input("up", n.x, n.y - 40);
    CHECK(lv_obj_has_state(notice, LV_STATE_CHECKED) == previous && shot("notice-cancelled", "shop.notification-unchanged"));
    CHECK(show(notice));
    tap_obj(notice);
    CHECK(lv_obj_has_state(notice, LV_STATE_CHECKED) != previous);
    CHECK(shot("notice", "shop.notification-toggled"));
    return 0;
}

static int scenarios(void) {
    lv_obj_t *content = lv_tabview_get_content(tabs);
    lv_obj_t *profile = lv_obj_get_child(content, 0), *analytics = lv_obj_get_child(content, 1);
    lv_obj_t *shop = lv_obj_get_child(content, 2);
    lv_obj_t *birth = find(profile, &lv_textarea_class, 2);
    lv_obj_t *notice = find(shop, &lv_checkbox_class, 0);
    CHECK(birth && notice);
    bool previous = lv_obj_has_state(notice, LV_STATE_CHECKED);
    CHECK(!profile_inputs(profile, birth));
    CHECK(!analytics_inputs(analytics));
    CHECK(!shop_inputs(shop, notice, previous));
    lv_obj_t *colors = lv_obj_get_child(tabs, -2), *toggle = lv_obj_get_child(tabs, -1);
    lv_color_t prev = lv_theme_get_color_primary(tabs);
    tap_obj(toggle);
    advance(260);
    CHECK(lv_obj_get_width(colors) > width / 2 && shot("palette", "theme.palette-open"));
    tap_obj(lv_obj_get_child(colors, 1));
    CHECK(lv_color_to_u32(lv_theme_get_color_primary(tabs)) != lv_color_to_u32(prev));
    printf("obs theme primary_rgb %06x\n", (unsigned)lv_color_to_u32(lv_theme_get_color_primary(tabs)) & 0xffffff);
    CHECK(shot("theme", "theme.accent-changed"));
    CHECK(tab(0) && !strncmp(lv_textarea_get_text(birth), "15.", 3));
    CHECK(shot("returned", "page.profile-returned"));
    CHECK(tab(1) && shot("analytics-returned", "page.analytics-returned"));
    CHECK(tab(2) && lv_obj_has_state(notice, LV_STATE_CHECKED) != previous);
    CHECK(shot("shop-returned", "page.shop-returned"));
    return 0;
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
    display = lv_display_create(width, height);
    lv_display_set_color_format(display, LV_COLOR_FORMAT_RGB565);
    lv_display_set_buffers(display, band, NULL, width * 32 * 2, LV_DISPLAY_RENDER_MODE_PARTIAL);
    lv_display_set_flush_cb(display, flush);
    lv_indev_t *device = lv_indev_create();
    lv_indev_set_type(device, LV_INDEV_TYPE_POINTER);
    lv_indev_set_read_cb(device, read_pointer);
    lv_demo_widgets();
    advance(100);
    tabs=lv_obj_get_child(lv_screen_active(),0); bar=lv_tabview_get_tab_bar(tabs);
    return scenarios();
}
