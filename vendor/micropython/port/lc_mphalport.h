// SPDX-License-Identifier: GPL-3.0-only
#include "port/mphalport.h"

// BACK is the only interrupt key: micropython.kbd_intr() changes nothing.
static inline void mp_hal_set_interrupt_char(int c) {
    (void)c;
}

// Returns CHAR_CTRL_C when interrupted.
struct _vstr_t;
int lc_python_readline(struct _vstr_t *line, const char *prompt);
#define mp_hal_readline(line, prompt) lc_python_readline(line, prompt)
