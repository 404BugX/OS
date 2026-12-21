#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Adapts upstream eigenmath.c to LibreCalc. See README.md.

Usage: python3 port.py <upstream eigenmath.c> > eigenmath.c
"""

import re
import sys

source = open(sys.argv[1], encoding="utf-8").read()


def replace(old, new, count=1, regex=False):
    """Replaces `old` exactly `count` times, so an upstream change can't slip through."""
    global source
    found = len(re.findall(old, source, re.M)) if regex else source.count(old)
    if found != count:
        sys.exit(f"port.py: expected {count} match(es) of {old!r}, found {found}")
    source = re.sub(old, new, source, flags=re.M) if regex else source.replace(old, new)


# libc: everything comes from port.h and port.c, LibreCalc has no C library.
replace("#include <stdio.h>\n", '#include "port.h"\n')
for header in ("stdlib", "stdint", "ctype", "fcntl", "unistd", "string", "setjmp", "math", "errno", "time"):
    replace(f"\n#include <{header}.h>\n", "\n")

# Sizes are in port.h, for port.c too.
for define in ("STACKSIZE 100000", "BLOCKSIZE 10000", "MAXBLOCKS 2000", "BUCKETSIZE 100", "STRBUFLEN 1000"):
    replace(f"#define {define}", "")

# An app's globals must fit in one 4 KiB page: the big arrays move to the heap (port.c).
for name in ("stack", "symtab", "binding", "usrfunc"):
    size = "STACKSIZE" if name == "stack" else "27 * BUCKETSIZE"
    replace(f"extern struct atom *{name}[{size}];", f"extern struct atom **{name};")
    replace(f"\nstruct atom *{name}[{size}];", f"\nstruct atom **{name};")
replace("extern char strbuf[];", "extern char *strbuf;")
replace("\nchar strbuf[STRBUFLEN];", "\nchar *strbuf;")

# Read-only tables go to flash instead of RAM.
replace(r"^int primetab\[NPRIME\]", "const unsigned short primetab[NPRIME]", regex=True)
replace(r"^int symbol_unicode_tab\[", "const int symbol_unicode_tab[", regex=True)
replace(r"^char \*symbol_name_tab\[", "char *const symbol_name_tab[", regex=True)
replace(r"^char \*(integral_tab\w*)\[\]", r"char *const \1[]", count=5, regex=True)
replace(r"^char \*init_script =", "char *const init_script =", regex=True)
replace("} stab[] = {", "} const stab[] = {")
replace("struct atom *F, char **table, int n)", "struct atom *F, char *const *table, int n)", count=2)

# No console, files or process: main.c and readfile.c are replaced by port.c.
start = source.index("int\nmain(int argc, char *argv[])")
end = source.index("void\ndisplay(void)")
source = source[:start] + source[end:]
replace("void\nprintbuf(char *s, int color)\n{\n\tfputs(s, stdout);\n}\n", "")
start = source.index("char *\nreadfile(char *filename)")
end = source.index("\n}\n", start) + 3
source = source[:start] + source[end:]

# Recursion runs on a separate C stack (port.c): stop before it overflows.
replace(
    "\tif (eval_level > 1000)\n",
    "\tif (eval_level > 1000 || port_stack_low())\n",
)

sys.stdout.write(source)
