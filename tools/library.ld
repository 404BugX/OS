/* SPDX-License-Identifier: GPL-3.0-only */

/* The build places this library after the kernel. It runs in the calling app's context. */
ENTRY(librecalc_ui_draw)
INCLUDE tools/shared_ram.ld

/* Separate segments, or the file would span the gap between flash and RAM. */
PHDRS
{
  flash PT_LOAD;
  ram PT_LOAD;
}

SECTIONS
{
  .text __shared_flash : { *(.text .text.*) } :flash
  .rodata : { *(.rodata .rodata.*) }
  .ARM.exidx : { *(.ARM.exidx .ARM.exidx.*) }
  .data : { *(.data .data.*) }
  /* Statics start zeroed, in the calling app's globals page (tools/shared_ram.ld). */
  .bss __shared_ram (NOLOAD) : { *(.bss .bss.* COMMON) } :ram
}

ASSERT(SIZEOF(.data) == 0, "a shared library's statics must start zeroed: nothing loads .data");
ASSERT(__shared_ram + SIZEOF(.bss) <= __shared_ram_end, "shared library statics outgrew tools/shared_ram.ld");
