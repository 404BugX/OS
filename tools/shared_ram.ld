/* SPDX-License-Identifier: GPL-3.0-only */

/* Every app's globals are one 4 KiB page at the start of AXI SRAM (kernel/src/process.rs),
   which the kernel zeroes at launch and keeps while the app is paused. Its last bytes hold
   the shared library's statics (Eigenmath's state, for example), so each app has its own copy:
   app globals end below __shared_ram (tools/app.ld), and the library's .bss lives there
   (tools/library.ld). */
__shared_ram = 0x24000000 + 0x1000 - 0x200;
__shared_ram_end = 0x24000000 + 0x1000;
