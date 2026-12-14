# SPDX-License-Identifier: 0BSD
# Builds the demo the way nwlink's flags build any .nwa, with LibreCalc's eadk.h. To build with
# NumWorks' eadk.h instead, pass EADK_INCLUDE=/path/to/the/folder/holding/eadk.
#   make                 build/demo.nwa, which runs on Epsilon (nwlink) and on LibreCalc
#   make install         install it over USB while the calculator shows Home
#   make dfu             build/demo.dfu, for the bootloader's DFU mode

ROOT := ../..
EADK_INCLUDE ?= $(ROOT)/kernel/eadk/include
LCNWA := python3 $(ROOT)/tools/lcnwa.py
CC := arm-none-eabi-gcc

# nwlink eadk-cflags-device / eadk-ldflags-device
CFLAGS := -mthumb -mfloat-abi=hard -mcpu=cortex-m7 -mfpu=fpv5-sp-d16 -DPLATFORM_DEVICE=1
CFLAGS += -I$(EADK_INCLUDE) -I$(ROOT)/kernel/eadk/include
CFLAGS += -Os -Wall -Wno-unused-parameter -ffunction-sections -fdata-sections
LDFLAGS := -Wl,--relocatable -nostartfiles -nostdlib

.PHONY: all install dfu clean
all: build/demo.nwa

build/demo.nwa: build/main.o build/icon.o
	$(CC) $(CFLAGS) $(LDFLAGS) $^ -o $@

build/main.o: main.c $(EADK_INCLUDE)/eadk/eadk.h $(ROOT)/kernel/eadk/include/librecalc.h | build
	$(CC) $(CFLAGS) -c $< -o $@

build/icon.o: icon.png | build
	$(LCNWA) icon $< -o $@

install: build/demo.nwa
	$(LCNWA) install $<

dfu: build/demo.nwa
	$(LCNWA) dfu $< -o build/demo.dfu

build:
	mkdir -p $@

clean:
	rm -rf build
