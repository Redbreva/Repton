#!/usr/bin/env python3
"""Drop-in 4x2 Pixar 3D sprite-sheet slicer for Repton & Repton Two.

When image-generation quota resets, drop generated 4x2 multi-pose sheets
(transparent RGBA or uniform #12151C dark studio background) and run e.g.:

    python3 tools/extract_pixar_repton_sheets.py repton_sheet.png --kind repton
    python3 tools/extract_pixar_repton_sheets.py monster_props.png --kind monster_props
    python3 tools/extract_pixar_repton_sheets.py r3_props.png --kind r3_props

Outputs crisp 192x192 RGBA PNGs directly into `assets/sprites/pixar/`,
auto-mirroring `walk_right_1..4` -> `walk_left_1..4` and `look_right` -> `look_left`.
"""
from __future__ import annotations

import argparse
from collections import deque
from pathlib import Path
from PIL import Image

OUT_DIR = Path(__file__).resolve().parent.parent / "assets" / "sprites" / "pixar"
SIZE = 192


def strip_studio_bg(img: Image.Image) -> Image.Image:
    rgba = img.convert("RGBA")
    w, h = rgba.size
    px = rgba.load()
    # If already transparent, keep alpha as-is
    if any(px[x, 0][3] < 16 for x in (0, w // 2, w - 1)):
        return rgba

    # Estimate background color from 4 corners (#12151C-style uniform background)
    corners = [px[0, 0][:3], px[w - 1, 0][:3], px[0, h - 1][:3], px[w - 1, h - 1][:3]]
    bg = tuple(sum(c[i] for c in corners) // 4 for i in range(3))

    def is_bg(r, g, b):
        return abs(r - bg[0]) + abs(g - bg[1]) + abs(b - bg[2]) <= 42

    visited = bytearray(w * h)
    q = deque()

    def seed(x, y):
        i = y * w + x
        if visited[i]:
            return
        if is_bg(*px[x, y][:3]):
            visited[i] = 1
            q.append((x, y))

    for x in range(w):
        seed(x, 0)
        seed(x, h - 1)
    for y in range(h):
        seed(0, y)
        seed(w - 1, y)

    while q:
        x, y = q.popleft()
        px[x, y] = (0, 0, 0, 0)
        if x > 0:
            seed(x - 1, y)
        if x + 1 < w:
            seed(x + 1, y)
        if y > 0:
            seed(x, y - 1)
        if y + 1 < h:
            seed(x, y + 1)
    return rgba


def fit_square(img: Image.Image, fill_fraction: float = 0.92) -> Image.Image:
    bbox = img.getbbox()
    if bbox is None:
        raise ValueError("Empty cell in sprite sheet")
    crop = img.crop(bbox)
    tw, th = crop.size
    target = int(SIZE * fill_fraction)
    scale = min(target / float(tw), target / float(th))
    nw, nh = max(1, int(round(tw * scale))), max(1, int(round(th * scale)))
    resized = crop.resize((nw, nh), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    canvas.paste(resized, ((SIZE - nw) // 2, (SIZE - nh) // 2), resized)
    return canvas


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("sheet", help="Path to 4x2 PNG/JPG sprite sheet")
    ap.add_argument("--kind", choices=["repton", "monster_props", "r3_props"], required=True)
    ap.add_argument("--top-inset", type=int, default=8)
    ap.add_argument("--side-inset", type=int, default=8)
    args = ap.parse_args()

    sheet = Image.open(args.sheet).convert("RGBA")
    cw, ch = sheet.size[0] // 4, sheet.size[1] // 2
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    layouts = {
        "repton": [
            (0, 0, "repton_stand"),
            (1, 0, "repton_stand_look_right"),
            (2, 0, "repton_climb_left"),
            (3, 0, "repton_climb_right"),
            (0, 1, "repton_walk_right_1"),
            (1, 1, "repton_walk_right_2"),
            (2, 1, "repton_walk_right_3"),
            (3, 1, "repton_walk_right_4"),
        ],
        "monster_props": [
            (0, 0, "monster_standing"),
            (1, 0, "monster_left_hand"),
            (2, 0, "monster_right_hand"),
            (3, 0, "rock"),
            (0, 1, "diamond"),
            (1, 1, "egg"),
            (2, 1, "egg_cracked"),
            (3, 1, "safe"),
        ],
        "r3_props": [
            (0, 0, "key"),
            (1, 0, "r3_skull"),
            (2, 0, "r3_spirit_1"),
            (3, 0, "r3_spirit_2"),
            (0, 1, "r3_crown"),
            (1, 1, "r3_fungus"),
            (2, 1, "r3_transporter"),
            (3, 1, "r3_time_capsule"),
        ],
    }

    for col, row, name in layouts[args.kind]:
        box = (
            col * cw + args.side_inset,
            row * ch + args.top_inset,
            (col + 1) * cw - args.side_inset,
            (row + 1) * ch - args.side_inset,
        )
        spr = fit_square(strip_studio_bg(sheet.crop(box)))
        spr.save(OUT_DIR / f"{name}.png", "PNG")
        print(f"Wrote {name}.png")
        if name == "repton_stand_look_right":
            spr.transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(OUT_DIR / "repton_stand_look_left.png", "PNG")
            print("Mirrored -> repton_stand_look_left.png")
        elif name.startswith("repton_walk_right_"):
            left_name = name.replace("right", "left")
            spr.transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(OUT_DIR / f"{left_name}.png", "PNG")
            print(f"Mirrored -> {left_name}.png")


if __name__ == "__main__":
    main()
