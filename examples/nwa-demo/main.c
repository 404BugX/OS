// SPDX-License-Identifier: 0BSD
// An external app that runs on both Epsilon and LibreCalc: it uses NumWorks' eadk.h everywhere,
// and LibreCalc's LED from librecalc.h only where lc_available() says it exists.

#include <eadk/eadk.h>
#include <librecalc.h>

const char eadk_app_name[] __attribute__((section(".rodata.eadk_app_name"))) = "LED Demo";
const uint32_t eadk_api_level __attribute__((section(".rodata.eadk_api_level"))) = 0;

static const eadk_color_t background = 0x18E7;
static const eadk_color_t foreground = 0xFFFF;
static const eadk_color_t muted = 0x9CF3;

static const struct {
  eadk_event_t event;
  eadk_color_t color;
  const char *name;
} colors[] = {
    {eadk_event_one, 0xF800, "red"},
    {eadk_event_two, 0x07E0, "green"},
    {eadk_event_three, 0x001F, "blue"},
    {eadk_event_four, 0xFFE0, "yellow"},
    {eadk_event_zero, 0x0000, "off"},
};

static char *append(char *to, const char *text) {
  while (*text) *to++ = *text++;
  *to = 0;
  return to;
}

static char *append_number(char *to, uint32_t value) {
  char digits[10];
  int count = 0;
  do digits[count++] = '0' + value % 10; while (value /= 10);
  while (count) *to++ = digits[--count];
  *to = 0;
  return to;
}

static void text_at(const char *text, uint16_t x, uint16_t y, bool large, eadk_color_t color) {
  eadk_display_draw_string(text, (eadk_point_t){x, y}, large, color, background);
}

static void line(const char *text, uint16_t y, bool large, eadk_color_t color) {
  text_at(text, 12, y, large, color);
}

static void draw_led(eadk_color_t color, const char *name) {
  eadk_display_push_rect_uniform((eadk_rect_t){12, 150, 296, 40}, background);
  eadk_display_push_rect_uniform((eadk_rect_t){12, 150, 40, 40}, muted);
  eadk_display_push_rect_uniform((eadk_rect_t){14, 152, 36, 36}, color);
  char text[32];
  append(append(text, "LED: "), name);
  text_at(text, 64, 161, true, foreground);
}

int main(int argc, char *argv[]) {
  eadk_display_push_rect_uniform(eadk_screen_rect, background);
  line("LED Demo", 12, true, foreground);

  char text[64];
  if (lc_available()) {
    append_number(append(text, "LibreCalc, lc_api_level "), lc_api_level());
    line(text, 44, false, muted);
    line("1 red  2 green  3 blue  4 yellow", 80, false, foreground);
    line("0 off  Back quits", 100, false, foreground);
    draw_led(0x0000, "off");
  } else {
    line("Epsilon: this calculator has no LED API.", 44, false, muted);
    line("Back quits", 80, false, foreground);
  }

  while (true) {
    int32_t timeout = 1000;
    eadk_event_t event = eadk_event_get(&timeout);
    if (event == eadk_event_back) break;
    if (!lc_available()) continue;
    for (unsigned i = 0; i < sizeof colors / sizeof *colors; i++) {
      if (colors[i].event == event) {
        lc_led_set(colors[i].color);
        draw_led(colors[i].color, colors[i].name);
      }
    }
  }
  return 0;
}
