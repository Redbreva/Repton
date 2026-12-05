#!/usr/bin/env python3
"""Builds custom.home/packs/my_test-pack.bbc: a 9,760-byte Repton 3 pack whose 8 small screens
each try one thing, for the trace scripts. Sprites are Prelude's (assets/repton3/prelude.bbc)."""
import os

ROCK, DIAMOND, GROUND1, GROUND2, TIME_CAPSULE, SKULL, EMPTY, WALL = 0, 1, 2, 3, 4, 5, 6, 7
SAFE, CAGE, EGG, KEY, FUNGUS, TIMEBOMB, TRANSPORTER, CROWN, REPTON, SPIRIT = 22, 23, 24, 25, 26, 27, 28, 29, 30, 31
W, H = 28, 24


def blank():
    t = [WALL] * (W * H)
    for x in range(2, 21):
        t[2 * W + x] = EMPTY
    return t


def put(t, x, y, v):
    t[y * W + x] = v


levels = []  # (password, time, palette, transporters, tiles)

t = blank(); put(t, 2, 2, REPTON); put(t, 4, 2, DIAMOND)
levels.append(("ALPHA", 3000, [0, 1, 3, 2], [], t))

t = blank(); put(t, 2, 2, REPTON); put(t, 4, 2, KEY); put(t, 6, 2, SAFE)
levels.append(("BRAVO", 3000, [0, 4, 3, 6], [], t))

t = blank(); put(t, 2, 2, REPTON); put(t, 4, 2, TRANSPORTER)
for x in range(8, 21):
    put(t, x, 5, EMPTY)
put(t, 12, 5, DIAMOND)
levels.append(("CHARLIE", 3000, [0, 5, 3, 2], [(4, 2, 10, 5)], t))

t = blank(); put(t, 2, 2, REPTON)
for x, v in [(4, CROWN), (5, TIME_CAPSULE), (6, GROUND1), (7, GROUND2), (8, DIAMOND), (10, TIMEBOMB)]:
    put(t, x, 2, v)
levels.append(("DELTA", 3000, [0, 6, 3, 2], [], t))

t = [WALL] * (W * H)
for x in range(2, 9):
    put(t, x, 2, EMPTY)
for y in range(3, 6):
    put(t, 8, y, EMPTY)
for x in range(2, 13):
    put(t, x, 6, EMPTY)
put(t, 2, 2, REPTON); put(t, 8, 2, DIAMOND); put(t, 2, 6, SPIRIT); put(t, 5, 6, CAGE)
levels.append(("ECHO", 3000, [0, 1, 3, 2], [], t))

t = blank(); put(t, 2, 2, REPTON); put(t, 12, 2, DIAMOND)
for y in range(9, 12):
    for x in range(2, 11):
        put(t, x, y, GROUND1)
put(t, 2, 10, FUNGUS)
levels.append(("FOXTROT", 3000, [0, 4, 3, 6], [], t))

t = blank(); put(t, 2, 2, REPTON); put(t, 5, 2, DIAMOND)
for y in range(0, 7):
    put(t, 15, y, EMPTY)
put(t, 15, 0, EGG)
levels.append(("GOLF", 3000, [0, 5, 3, 2], [], t))

t = blank(); put(t, 2, 2, REPTON); put(t, 5, 2, DIAMOND)
put(t, 8, 1, EMPTY); put(t, 8, 0, ROCK); put(t, 12, 1, ROCK); put(t, 12, 0, SKULL)
levels.append(("HOTEL", 3000, [0, 6, 3, 2], [], t))

prelude = open(os.path.join(os.path.dirname(__file__), "../../assets/repton3/prelude.bbc"), "rb").read()
data = bytearray(0x2620)
for i, (pw, tm, pal, trs, tiles) in enumerate(levels):
    raw = [ord(c) for c in pw] + ([13] if len(pw) < 8 else [])
    raw += [0] * (8 - len(raw))
    for k in range(8):
        ptr = i * 8 + k
        data[ptr] = raw[k] ^ ((63 - ptr) & 0xFF)
    data[0x40 + i * 2] = tm & 0xFF
    data[0x40 + i * 2 + 1] = tm >> 8
    for k in range(4):
        e = trs[k] if k < len(trs) else (0xFF, 0xFF, 0xFF, 0xFF)
        data[0x60 + i * 16 + k * 4: 0x60 + i * 16 + k * 4 + 4] = bytes(e)
    data[0xE0 + i * 4: 0xE0 + i * 4 + 4] = bytes(pal)
    bits = 0
    for n, v in enumerate(tiles):
        bits |= (v & 31) << (5 * n)
    data[0x100 + i * 420: 0x100 + (i + 1) * 420] = bits.to_bytes(420, "little")
data[0x0E20:0x2620] = prelude[0x0E20:0x2620]
out = os.path.join(os.path.dirname(__file__), "custom.home/packs")
os.makedirs(out, exist_ok=True)
open(os.path.join(out, "my_test-pack.bbc"), "wb").write(bytes(data))
print(len(data))
