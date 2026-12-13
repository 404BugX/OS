// SPDX-License-Identifier: GPL-3.0-only
// What py/modbuiltins.c needs from MicroPython's shared/readline, which isn't vendored:
// the console reads lines itself (lc_python_readline).
#define CHAR_CTRL_C (3)
#define CHAR_CTRL_D (4)
