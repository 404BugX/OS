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

/* LibreCalc's additions to EADK, for external apps. Use them alongside NumWorks' eadk.h.
 *
 * They are weak symbols, so an app that uses them still links with NumWorks' nwlink and runs
 * on Epsilon: there they are null. Check lc_available(), or lc_api_level() for newer
 * additions, before calling one.
 *
 * Level 1: lc_api_level, lc_led_set. */

#ifndef LIBRECALC_H
#define LIBRECALC_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The level of additions this LibreCalc offers. */
__attribute__((weak)) uint32_t lc_api_level(void);

/* Lights the LED in an RGB565 color, like eadk_color_t; 0 turns it off. It turns off when
 * the app exits. Level 1. */
__attribute__((weak)) void lc_led_set(uint16_t color);

static inline bool lc_available(void) { return lc_api_level != 0; }

#ifdef __cplusplus
}
#endif

#endif
