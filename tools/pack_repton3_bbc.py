#!/usr/bin/env python3
"""
Pack KRepton episode directories (Prelude, Toccata, Finale) into authentic
9,760-byte (0x2620) BBC Micro Repton 3 binary pack files.

Exact BBC Micro Repton 3 layout (matches Gerald J. Holdsworth's Decoding Repton
and KRepton's ImporterBBC):
  0x0000..0x003F (64 B)   : 8 passwords (8 bytes each, XORed with (63 - offset), '\r' terminated)
  0x0040..0x004F (16 B)   : 8 time limits (u16 LE)
  0x0050..0x005F (16 B)   : 8 edit codes (u16 LE, 0x0000)
  0x0060..0x00DF (128 B)  : 8 x 4 transporters (4 bytes each: sx, sy, dx, dy; 0xFF = unused)
  0x00E0..0x00FF (32 B)   : 8 x 4-colour BBC physical palettes (0..7)
  0x0100..0x0E1F (3360 B) : 8 x 420-byte 5-bit packed 28x24 maps (8 tiles per 5 bytes)
  0x0E20..0x261F (6144 B) : 48 x 128-byte BBC MODE 5 sprites (4x4 character cells, 8 bytes/cell)
Total: 0x2620 = 9,760 bytes.
"""

import os
import struct
import sys
from PIL import Image

BBC_COLOURS = {
    (0, 0, 0): 0,
    (255, 0, 0): 1,
    (0, 255, 0): 2,
    (255, 255, 0): 3,
    (0, 0, 255): 4,
    (255, 0, 255): 5,
    (0, 255, 255): 6,
    (255, 255, 255): 7,
}

FILE_SIZE = 0x2620
NUM_MAPS = 8
MAP_W = 28
MAP_H = 24
NUM_SPRITES = 48


def pack_5bit_map(cells: list[int]) -> bytes:
    assert len(cells) == MAP_W * MAP_H
    out = bytearray()
    for i in range(0, len(cells), 8):
        c = [cells[i + j] & 0x1F for j in range(8)]
        b0 = c[0] | ((c[1] & 0x07) << 5)
        b1 = ((c[1] >> 3) & 0x03) | (c[2] << 2) | ((c[3] & 0x01) << 7)
        b2 = ((c[3] >> 1) & 0x0F) | ((c[4] & 0x0F) << 4)
        b3 = ((c[4] >> 4) & 0x01) | (c[5] << 1) | ((c[6] & 0x03) << 6)
        b4 = ((c[6] >> 2) & 0x07) | (c[7] << 3)
        out.extend((b0, b1, b2, b3, b4))
    assert len(out) == 420
    return bytes(out)


def encode_mode5_byte(c0: int, c1: int, c2: int, c3: int) -> int:
    """Encode 4 logical 2-bit pixels (left-to-right) into one BBC MODE 5 byte."""
    # ImporterBBC decodes: col = (((temp & 0x80) >> 3) + (temp & 0x08)) >> 3
    # i.e. bit 7 = col bit 1, bit 3 = col bit 0 (then shifts left for next pixel).
    out = 0
    for idx, col in enumerate((c0, c1, c2, c3)):
        shift = 3 - idx
        if col & 2:
            out |= 1 << (shift + 4)
        if col & 1:
            out |= 1 << shift
    return out


def pack_episode(ep_dir: str, out_path: str) -> None:
    buf = bytearray(FILE_SIZE)

    # Determine base palette from level 1 sprites.png so logical indices 0..3 stay consistent:
    # Logical 0 = Black (0), Logical 1 = level wall colour, Logical 2 = Green (2), Logical 3 = Yellow (3)
    base_im = Image.open(os.path.join(ep_dir, "sprites.png")).convert("RGB")
    base_cols = sorted(BBC_COLOURS[c] for c in set(base_im.getdata()))
    assert len(base_cols) <= 4, f"Expected <=4 colours, got {base_cols}"
    # Build canonical logical palette for level 1: [0, wall_col, 2, 3] if present
    def canonical_palette(cols: list[int]) -> list[int]:
        pal = [0, 1, 2, 3]
        others = [c for c in cols if c not in (0, 2, 3)]
        wall = others[0] if others else (1 if 1 in cols else (cols[1] if len(cols) > 1 else 1))
        pal[0] = 0 if 0 in cols else cols[0]
        pal[1] = wall
        pal[2] = 2 if 2 in cols else (cols[2] if len(cols) > 2 else 2)
        pal[3] = 3 if 3 in cols else (cols[3] if len(cols) > 3 else 3)
        return pal

    base_pal = canonical_palette(base_cols)
    base_col_to_log = {phys: idx for idx, phys in enumerate(base_pal)}

    for lvl in range(NUM_MAPS):
        map_path = os.path.join(ep_dir, f"map{lvl + 1}")
        lines = open(map_path, "r", encoding="utf-8").read().splitlines()
        w, h, num_tr, secs = map(int, lines[0].split())
        assert w == MAP_W and h == MAP_H, f"{map_path}: expected 28x24, got {w}x{h}"
        pw = lines[1].strip().encode("ascii")[:7]

        # Password at 0x0000 + lvl*8 (XORed with 63 - ptr, terminated with '\r')
        ptr = lvl * 8
        pw_bytes = pw + b"\r" + b"\r" * (7 - len(pw))
        for j in range(8):
            buf[ptr + j] = pw_bytes[j] ^ (63 - (ptr + j))

        # Time limit at 0x0040 + lvl*2
        struct.pack_into("<H", buf, 0x0040 + lvl * 2, secs)

        # Transporters at 0x0060 + lvl*16 (4 entries of 4 bytes, 0xFF if unused)
        tr_base = 0x0060 + lvl * 16
        for t in range(4):
            if t < num_tr:
                ox, oy, dx, dy = map(int, lines[2 + t].split())
                buf[tr_base + t * 4 + 0] = ox
                buf[tr_base + t * 4 + 1] = oy
                buf[tr_base + t * 4 + 2] = dx
                buf[tr_base + t * 4 + 3] = dy
            else:
                buf[tr_base + t * 4 + 0] = 0xFF
                buf[tr_base + t * 4 + 1] = 0xFF
                buf[tr_base + t * 4 + 2] = 0xFF
                buf[tr_base + t * 4 + 3] = 0xFF

        # Palette at 0x00E0 + lvl*4
        sp_path = os.path.join(ep_dir, f"sprites{lvl + 1}.png")
        if not os.path.exists(sp_path):
            sp_path = os.path.join(ep_dir, "sprites.png")
        im_lvl = Image.open(sp_path).convert("RGB")
        lvl_cols = sorted(BBC_COLOURS[c] for c in set(im_lvl.getdata()))
        pal = canonical_palette(lvl_cols)
        for c in range(4):
            buf[0x00E0 + lvl * 4 + c] = pal[c]

        # Map data at 0x0100 + lvl*420
        grid_lines = lines[2 + num_tr : 2 + num_tr + MAP_H]
        assert len(grid_lines) == MAP_H
        cells = []
        for row in grid_lines:
            assert len(row) == MAP_W
            for ch in row:
                cells.append(ord(ch) - ord("A"))
        packed_map = pack_5bit_map(cells)
        buf[0x0100 + lvl * 420 : 0x0100 + (lvl + 1) * 420] = packed_map

    # Sprites at 0x0E20: 48 sprites x 128 bytes (8 columns x 6 rows of 32x32 in sprites.png)
    ptr = 0x0E20
    for s in range(NUM_SPRITES):
        ox = (s % 8) * 32
        oy = (s // 8) * 32
        for j in range(128):
            sx = 2 * ((j % 32) // 8) * 4
            sy = (j % 8) + 8 * (j // 32)
            cols = []
            for k in range(4):
                px = ox + sx + k * 2
                py = oy + sy
                phys = BBC_COLOURS[base_im.getpixel((px, py))]
                cols.append(base_col_to_log.get(phys, 0))
            buf[ptr] = encode_mode5_byte(*cols)
            ptr += 1

    assert ptr == FILE_SIZE
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(buf)
    print(f"Wrote {out_path} ({len(buf)} bytes)")


def main() -> None:
    krepton_eps = "/tmp/krepton/episodes"
    out_dir = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "repton3")
    for name in ("prelude", "toccata", "finale"):
        pack_episode(os.path.join(krepton_eps, name), os.path.join(out_dir, f"{name}.bbc"))


if __name__ == "__main__":
    main()
