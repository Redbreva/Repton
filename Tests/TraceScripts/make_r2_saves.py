#!/usr/bin/env python3
"""Writes the saved Repton Two worlds some scripts start from (<name>.home/savegame.bin).

Usage: make_r2_saves.py FRESH_SAVE
FRESH_SAVE is the savegame.bin of a new world, made by pressing F4 on the status screen, e.g.
  printf '20 tap F4\\n' > s.txt; HOME=$(mktemp -d) repton-trace repton2 s.txt 30 assets
  (then "$HOME/Library/Application Support/Repton Two/savegame.bin").
Each save moves Repton to another screen and place, and may change lives or tiles. The layout
is v1.0's: "R2W1", screen, respawn screen, respawn x, y, view x, y, score, hi-score, lives (each
4 bytes, little-endian), 64 transporter flags, 42 jigsaw flags, then per screen a visited flag and
1024 tiles.
"""
import os
import struct
import sys

SCREENS = 128


def place(b, screen, x, y, lives=3, score=0, hi=0, visited=(), respawn=None):
    rs, rx, ry = respawn or (screen, x, y)
    b[4] = screen
    b[5] = rs
    b[6] = rx
    b[7] = ry
    b[8] = (x * 4 - 14) & 0xFF
    b[9] = (y * 4 - 14) & 0xFF
    b[10:22] = struct.pack('<IIi', score, hi, lives)
    for s in set(visited) | {screen}:
        b[SCREENS + s * 1025] = 1


def tile(b, screen, x, y, v):
    b[SCREENS + screen * 1025 + 1 + y * 32 + x] = v


def write(name, b):
    d = os.path.join(os.path.dirname(os.path.abspath(__file__)), name + '.home')
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, 'savegame.bin'), 'wb') as f:
        f.write(bytes(b))


def main():
    fresh = bytearray(open(sys.argv[1], 'rb').read())
    assert len(fresh) == 16528 and fresh[:4] == b'R2W1'
    for name, scr, x, y in [('r2_walk_b', 1, 13, 2), ('r2_walk_d', 3, 15, 4), ('r2_walk_g', 6, 20, 1),
                            ('r2_walk_h', 7, 10, 8), ('r2_walk_p', 15, 27, 2)]:
        b = bytearray(fresh)
        place(b, scr, x, y, score=1200, hi=5000, visited=(0, 2, 5))
        write(name, b)
    # Screen A, one right of the status trigger, coming back after a death two right of the
    # finish. Lives 1 (two left), a high score.
    b = bytearray(fresh)
    place(b, 0, 25, 3, lives=1, score=4321, hi=9000, respawn=(0, 30, 3))
    write('r2_ui', b)
    # Screen A's empty bottom rows made a corridor along row 30 with a wall floor (v1.0's rocks
    # and eggs never look at row 31): Repton at (1,30), then earth, a diamond, a key (with a safe
    # above), jigsaw piece 41, a rock, and an egg that falls, cracks and hatches a monster that the
    # rock is then pushed onto.
    b = bytearray(fresh)
    place(b, 0, 1, 30)
    for x in range(16):
        tile(b, 0, x, 31, 16)
    for x, v in [(3, 3), (5, 6), (7, 7), (9, 32 + 41), (11, 14), (14, 16)]:
        tile(b, 0, x, 30, v)
    tile(b, 0, 7, 28, 13)
    tile(b, 0, 13, 28, 15)
    write('r2_corridor', b)
    # Screen A's bottom row made a trap: Repton at (5,30) on a wall floor, a rock at (4,29) that
    # drops in front of him as he steps left, and wall at (3,30) so it cannot be pushed.
    b = bytearray(fresh)
    place(b, 0, 5, 30)
    for x in range(12):
        tile(b, 0, x, 31, 16)
    tile(b, 0, 3, 30, 16)
    tile(b, 0, 4, 29, 14)
    write('r2_stuck', b)
    # Screen A, three left of the transporter at (15,1).
    b = bytearray(fresh)
    place(b, 0, 12, 1)
    write('r2_transport', b)
    # The last life on screen A's start.
    b = bytearray(fresh)
    place(b, 0, 16, 7, lives=0, score=77, hi=78)
    write('r2_gameover', b)


main()
