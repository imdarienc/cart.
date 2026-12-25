#!/usr/bin/env python3
"""Writes the puff of breath for blowing on a cart: blow_sound.py crates/slot/assets/blow.pcm

Noise through two filters, 48 kHz, one channel, 16 bits, like the other sounds of the carts.
"""
import math
import random
import struct
import sys

HZ, LONG = 48_000, 0.40

random.seed(8)
low = high = slow = 0.0
out = []
for i in range(int(HZ * LONG)):
    t = i / HZ
    breath = min(1, t / 0.05) * math.exp(-max(0, t - 0.09) * 9) * (1 - t / LONG)
    cut = 0.10 + 0.16 * breath
    low += cut * (random.uniform(-1, 1) - low)
    high += cut * (low - high)
    slow += 0.02 * (high - slow)
    out.append((high - slow) * breath)
top = max(map(abs, out))
with open(sys.argv[1], "wb") as f:
    f.write(b"".join(struct.pack("<h", int(v / top * 21_000)) for v in out))
