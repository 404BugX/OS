/* SPDX-License-Identifier: 0BSD
 *
 * Copyright (C) 2026 The LibreCalc Project
 *
 * Permission to use, copy, modify, and/or distribute this software for any purpose with or
 * without fee is hereby granted.
 *
 * THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO
 * THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT
 * SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR
 * ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF
 * CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE
 * OR PERFORMANCE OF THIS SOFTWARE. */

/* LibreCalc's own declaration of EADK, the external app API of NumWorks calculators, for
 * device builds. Apps built with it run on LibreCalc and on Epsilon.
 *
 * It is not NumWorks' eadk.h and may lag behind it: if an app needs something that is
 * missing here, put NumWorks' eadk.h (shipped with nwlink and Epsilon) first on the include
 * path instead. LibreCalc's additions are in librecalc.h. */

#ifndef EADK_H
#define EADK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* RGB565 */
typedef uint16_t eadk_color_t;

static const eadk_color_t eadk_color_black = 0x0000;
static const eadk_color_t eadk_color_white = 0xFFFF;
static const eadk_color_t eadk_color_red = 0xF800;
static const eadk_color_t eadk_color_green = 0x07E0;
static const eadk_color_t eadk_color_blue = 0x001F;

typedef struct {
  uint16_t x, y;
} eadk_point_t;

typedef struct {
  uint16_t x, y, width, height;
} eadk_rect_t;

#define EADK_SCREEN_WIDTH 320
#define EADK_SCREEN_HEIGHT 240
static const eadk_rect_t eadk_screen_rect = {0, 0, EADK_SCREEN_WIDTH, EADK_SCREEN_HEIGHT};

/* One bit per key, at the key's eadk_key_t position. */
typedef uint64_t eadk_keyboard_state_t;

typedef enum {
  eadk_key_left = 0,
  eadk_key_up,
  eadk_key_down,
  eadk_key_right,
  eadk_key_ok,
  eadk_key_back,
  eadk_key_home,
  eadk_key_on_off = 8,
  eadk_key_shift = 12,
  eadk_key_alpha,
  eadk_key_xnt,
  eadk_key_var,
  eadk_key_toolbox,
  eadk_key_backspace,
  eadk_key_exp,
  eadk_key_ln,
  eadk_key_log,
  eadk_key_imaginary,
  eadk_key_comma,
  eadk_key_power,
  eadk_key_sine,
  eadk_key_cosine,
  eadk_key_tangent,
  eadk_key_pi,
  eadk_key_sqrt,
  eadk_key_square,
  eadk_key_seven,
  eadk_key_eight,
  eadk_key_nine,
  eadk_key_left_parenthesis,
  eadk_key_right_parenthesis,
  eadk_key_four = 36,
  eadk_key_five,
  eadk_key_six,
  eadk_key_multiplication,
  eadk_key_division,
  eadk_key_one = 42,
  eadk_key_two,
  eadk_key_three,
  eadk_key_plus,
  eadk_key_minus,
  eadk_key_zero = 48,
  eadk_key_dot,
  eadk_key_ee,
  eadk_key_ans,
  eadk_key_exe,
} eadk_key_t;

eadk_keyboard_state_t eadk_keyboard_scan(void);

static inline bool eadk_keyboard_key_down(eadk_keyboard_state_t state, eadk_key_t key) {
  return (state >> (uint8_t)key) & 1;
}

/* A key's event has the key's number; the others follow Epsilon's event numbering. */
typedef uint16_t eadk_event_t;

enum {
  eadk_event_left = eadk_key_left,
  eadk_event_up = eadk_key_up,
  eadk_event_down = eadk_key_down,
  eadk_event_right = eadk_key_right,
  eadk_event_ok = eadk_key_ok,
  eadk_event_back = eadk_key_back,
  eadk_event_shift = eadk_key_shift,
  eadk_event_alpha = eadk_key_alpha,
  eadk_event_xnt = eadk_key_xnt,
  eadk_event_var = eadk_key_var,
  eadk_event_toolbox = eadk_key_toolbox,
  eadk_event_backspace = eadk_key_backspace,
  eadk_event_exp = eadk_key_exp,
  eadk_event_ln = eadk_key_ln,
  eadk_event_log = eadk_key_log,
  eadk_event_imaginary = eadk_key_imaginary,
  eadk_event_comma = eadk_key_comma,
  eadk_event_power = eadk_key_power,
  eadk_event_sine = eadk_key_sine,
  eadk_event_cosine = eadk_key_cosine,
  eadk_event_tangent = eadk_key_tangent,
  eadk_event_pi = eadk_key_pi,
  eadk_event_sqrt = eadk_key_sqrt,
  eadk_event_square = eadk_key_square,
  eadk_event_seven = eadk_key_seven,
  eadk_event_eight = eadk_key_eight,
  eadk_event_nine = eadk_key_nine,
  eadk_event_left_parenthesis = eadk_key_left_parenthesis,
  eadk_event_right_parenthesis = eadk_key_right_parenthesis,
  eadk_event_four = eadk_key_four,
  eadk_event_five = eadk_key_five,
  eadk_event_six = eadk_key_six,
  eadk_event_multiplication = eadk_key_multiplication,
  eadk_event_division = eadk_key_division,
  eadk_event_one = eadk_key_one,
  eadk_event_two = eadk_key_two,
  eadk_event_three = eadk_key_three,
  eadk_event_plus = eadk_key_plus,
  eadk_event_minus = eadk_key_minus,
  eadk_event_zero = eadk_key_zero,
  eadk_event_dot = eadk_key_dot,
  eadk_event_ee = eadk_key_ee,
  eadk_event_ans = eadk_key_ans,
  eadk_event_exe = eadk_key_exe,

  eadk_event_shift_left = 54,
  eadk_event_shift_up,
  eadk_event_shift_down,
  eadk_event_shift_right,
  eadk_event_alpha_lock = 67,
  eadk_event_cut,
  eadk_event_copy,
  eadk_event_paste,
  eadk_event_clear,
  eadk_event_left_bracket,
  eadk_event_right_bracket,
  eadk_event_left_brace,
  eadk_event_right_brace,
  eadk_event_underscore,
  eadk_event_sto,
  eadk_event_arcsine,
  eadk_event_arccosine,
  eadk_event_arctangent,
  eadk_event_equal,
  eadk_event_lower,
  eadk_event_greater,

  eadk_event_colon = 122,
  eadk_event_semicolon,
  eadk_event_double_quotes,
  eadk_event_percent,
  eadk_event_lower_a,
  eadk_event_lower_b,
  eadk_event_lower_c,
  eadk_event_lower_d,
  eadk_event_lower_e,
  eadk_event_lower_f,
  eadk_event_lower_g,
  eadk_event_lower_h,
  eadk_event_lower_i,
  eadk_event_lower_j,
  eadk_event_lower_k,
  eadk_event_lower_l,
  eadk_event_lower_m,
  eadk_event_lower_n,
  eadk_event_lower_o,
  eadk_event_lower_p,
  eadk_event_lower_q,
  eadk_event_lower_r = 144,
  eadk_event_lower_s,
  eadk_event_lower_t,
  eadk_event_lower_u,
  eadk_event_lower_v,
  eadk_event_lower_w = 150,
  eadk_event_lower_x,
  eadk_event_lower_y,
  eadk_event_lower_z,
  eadk_event_space,
  eadk_event_question = 156,
  eadk_event_exclamation,

  eadk_event_upper_a = 180,
  eadk_event_upper_b,
  eadk_event_upper_c,
  eadk_event_upper_d,
  eadk_event_upper_e,
  eadk_event_upper_f,
  eadk_event_upper_g,
  eadk_event_upper_h,
  eadk_event_upper_i,
  eadk_event_upper_j,
  eadk_event_upper_k,
  eadk_event_upper_l,
  eadk_event_upper_m,
  eadk_event_upper_n,
  eadk_event_upper_o,
  eadk_event_upper_p,
  eadk_event_upper_q,
  eadk_event_upper_r = 198,
  eadk_event_upper_s,
  eadk_event_upper_t,
  eadk_event_upper_u,
  eadk_event_upper_v,
  eadk_event_upper_w = 204,
  eadk_event_upper_x,
  eadk_event_upper_y,
  eadk_event_upper_z,
};

/* Waits up to *timeout ms for an event (forever if timeout is null) and lowers *timeout by
 * the time spent. */
eadk_event_t eadk_event_get(int32_t *timeout);

void eadk_backlight_set_brightness(uint8_t brightness);
uint8_t eadk_backlight_brightness(void);

/* Not in nwlink 1.0.0's runtime: avoid these in apps meant for Epsilon too. */
bool eadk_battery_is_charging(void);
uint8_t eadk_battery_level(void);
float eadk_battery_voltage(void);
bool eadk_usb_is_plugged(void);

void eadk_display_push_rect(eadk_rect_t rect, const eadk_color_t *pixels);
void eadk_display_push_rect_uniform(eadk_rect_t rect, eadk_color_t color);
void eadk_display_pull_rect(eadk_rect_t rect, eadk_color_t *pixels);
bool eadk_display_wait_for_vblank(void);
void eadk_display_draw_string(const char *text, eadk_point_t point, bool large_font,
                              eadk_color_t text_color, eadk_color_t background_color);

void eadk_timing_usleep(uint32_t us);
void eadk_timing_msleep(uint32_t ms);
uint64_t eadk_timing_millis(void);

uint32_t eadk_random(void);

/* The data linked in after the app, if any. */
extern const char *eadk_external_data;
extern size_t eadk_external_data_size;

#ifdef __cplusplus
}
#endif

#endif
