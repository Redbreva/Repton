#!/usr/bin/env python3
"""Generates native 192x192 miniature-diorama sprites into `assets/sprites/pixar/`
for Repton and Repton Two v2.2 (Pixar storybook diorama aesthetic).

- Renders supersampled at 384x384 -> LANCZOS downsample to 192x192 RGBA PNGs.
- Keeps terracotta red-channel dominance (`r > 110, r-g > 55, r-b > 65`) on brick
  and solid wall faces so `RgbaImage.tintedForLevelColour` tints blue, magenta,
  and cyan Repton 1/3 screens cleanly.
- Pure Python + NumPy + Pillow, deterministic seed, fast (~6 seconds total).
"""
from __future__ import annotations

import math
import os
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "assets" / "sprites" / "pixar"
SS = 384
OUT = 192

RNG = np.random.default_rng(20261221)


def norm3(v):
    a = np.asarray(v, dtype=np.float32)
    return a / np.linalg.norm(a)


KEY_L = norm3([-0.52, 0.64, 0.56])
FILL_L = norm3([0.62, -0.22, 0.75])
RIM_L = norm3([0.48, 0.56, -0.67])


def save_img(img: Image.Image, name: str) -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out = img.convert("RGBA").resize((OUT, OUT), Image.Resampling.LANCZOS)
    out.save(OUT_DIR / f"{name}.png", "PNG")


def make_grid(res: int = SS):
    lin = np.linspace(-1.0, 1.0, res, dtype=np.float32)
    yy, xx = np.meshgrid(lin, lin, indexing="ij")
    # yy up (+1 top, -1 bottom) to match 3D lighting
    return xx, -yy


def tileable_fbm(res: int, freq: float = 4.0, seed: int = 1) -> np.ndarray:
    """Fast smooth deterministic value noise."""
    g = np.linspace(0.0, 1.0, res, endpoint=False, dtype=np.float32)
    yy, xx = np.meshgrid(g, g, indexing="ij")
    u = xx * freq * math.tau
    v = yy * freq * math.tau
    s1 = seed * 1.618
    n = np.sin(u + np.cos(v + s1)) * np.cos(v - np.sin(u - s1 * 0.7))
    n += 0.50 * np.sin(u * 2.0 + v + s1 * 2.1) * np.cos(v * 2.0 - u)
    n += 0.25 * np.sin(u * 4.0 - v * 2.0 + s1 * 3.3)
    n += 0.14 * np.cos(u * 7.0 + v * 5.0 - s1 * 1.4)
    return (n / 1.89).astype(np.float32)


def grain_noise(res: int, amp: float = 6.0, seed: int = 7) -> np.ndarray:
    r = np.random.default_rng(seed)
    return r.normal(0.0, amp, (res, res, 1)).astype(np.float32)


# ---------------------------------------------------------------------------
# 1. Diorama Brick, Ashlar, Sandstone, Medallion & Mirror Walls
# ---------------------------------------------------------------------------

def render_brick_base(res: int = SS, rows: int = 6, cols: int = 3, warm_gold: bool = False) -> Image.Image:
    """Tactile miniature clay brick texture with recessed mortar, per-brick color shift & bevel catchlights."""
    noise = tileable_fbm(res, freq=2.0, seed=11 if not warm_gold else 29)
    micro = grain_noise(res, amp=4.5, seed=42 if not warm_gold else 99)

    mortar_col = np.array([154, 134, 112], dtype=np.float32) if not warm_gold else np.array([138, 120, 88], dtype=np.float32)
    arr = np.broadcast_to(mortar_col, (res, res, 3)).copy() + micro * 0.7

    rh = res / rows
    bw = res / cols
    gap = 5.0
    rng_local = np.random.default_rng(101 if not warm_gold else 202)

    brick_shifts = {}
    for r in range(rows):
        for c in range(-1, cols + 2):
            brick_shifts[(r, c % cols)] = (
                float(rng_local.uniform(-16, 16)),
                float(rng_local.uniform(-7, 7)),
                float(rng_local.uniform(-6, 6)),
            )

    for r in range(rows):
        y0 = int(round(r * rh + gap * 0.5))
        y1 = int(round((r + 1) * rh - gap * 0.5))
        offset = (bw * 0.5) if (r % 2 == 1) else 0.0
        for c in range(-1, cols + 2):
            x0 = int(round(c * bw + offset + gap * 0.5))
            x1 = int(round((c + 1) * bw + offset - gap * 0.5))
            cx0, cx1 = max(0, x0), min(res, x1)
            cy0, cy1 = max(0, y0), min(res, y1)
            if cx1 <= cx0 + 4 or cy1 <= cy0 + 4:
                continue

            dr, dg, db = brick_shifts[(r, c % cols)]
            if warm_gold:
                base = np.array([212 + dr, 162 + dg * 1.4, 72 + db], dtype=np.float32)
            else:
                # Keep strong terracotta red delta so tintedForLevelColour cleanly shifts to blue/magenta/cyan
                base = np.array([np.clip(188 + dr, 152, 224), np.clip(64 + dg, 44, 84), np.clip(46 + db, 30, 66)], dtype=np.float32)

            sub_h, sub_w = cy1 - cy0, cx1 - cx0
            py = np.linspace(0.0, 1.0, sub_h, dtype=np.float32)[:, None]
            px = np.linspace(0.0, 1.0, sub_w, dtype=np.float32)[None, :]

            # Soft rounded brick bevel lighting (warm top-left key, soft bottom-right shadow)
            bevel = np.ones((sub_h, sub_w), dtype=np.float32)
            bevel += np.clip((0.20 - py) / 0.20, 0.0, 1.0) * 0.16
            bevel += np.clip((0.12 - px) / 0.12, 0.0, 1.0) * 0.08
            bevel -= np.clip((py - 0.78) / 0.22, 0.0, 1.0) * 0.24
            bevel -= np.clip((px - 0.86) / 0.14, 0.0, 1.0) * 0.16

            # Soft clay texture variation
            clay = 1.0 + noise[cy0:cy1, cx0:cx1] * 0.07

            # Tiny dark AO right inside mortar lip
            top_edge = np.clip((y0 + 3 - np.arange(cy0, cy1)[:, None]) * 0.3, 0.0, 1.0)
            col_patch = base[None, None, :] * (bevel * clay)[:, :, None] + micro[cy0:cy1, cx0:cx1]
            col_patch -= top_edge[:, :, None] * 14.0

            arr[cy0:cy1, cx0:cx1] = np.clip(col_patch, 0, 255)

    # Extra crisp warm top highlight + dark mortar underside line across full rows
    for r in range(rows):
        my = int(round(r * rh))
        if 1 <= my < res - 2:
            arr[my - 1:my + 1, :] = np.clip(arr[my - 1:my + 1, :] * 0.72, 0, 255)

    rgba = np.dstack([arr.astype(np.uint8), np.full((res, res), 255, dtype=np.uint8)])
    return Image.fromarray(rgba, "RGBA")


def render_ashlar_base(res: int = SS) -> Image.Image:
    """Dressed miniature terracotta stone blocks (seamless solid wall variant)."""
    noise = tileable_fbm(res, freq=3.0, seed=55)
    micro = grain_noise(res, amp=3.8, seed=71)
    base = np.array([182.0, 58.0, 42.0], dtype=np.float32)
    arr = base[None, None, :] * (1.0 + noise[:, :, None] * 0.08) + micro
    # Faint dressed horizontal course lines
    for y in (0, res // 2):
        if y + 4 < res:
            arr[y:y + 3, :] *= 0.86
            arr[y + 3:y + 6, :] = np.clip(arr[y + 3:y + 6, :] * 1.08, 0, 255)
    rgba = np.dstack([np.clip(arr, 0, 255).astype(np.uint8), np.full((res, res), 255, dtype=np.uint8)])
    return Image.fromarray(rgba, "RGBA")


def make_wall_tile(base_img: Image.Image, edges: str, round_corner: str | None = None) -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    mask = Image.new("L", (SS, SS), 255)
    md = ImageDraw.Draw(mask)
    rad = 128
    if round_corner == "tl":
        md.rectangle([0, 0, rad, rad], fill=0)
        md.pieslice([0, 0, rad * 2, rad * 2], 180, 270, fill=255)
    elif round_corner == "tr":
        md.rectangle([SS - rad, 0, SS, rad], fill=0)
        md.pieslice([SS - rad * 2, 0, SS, rad * 2], 270, 360, fill=255)
    elif round_corner == "bl":
        md.rectangle([0, SS - rad, rad, SS], fill=0)
        md.pieslice([0, SS - rad * 2, rad * 2, SS], 90, 180, fill=255)
    elif round_corner == "br":
        md.rectangle([SS - rad, SS - rad, SS, SS], fill=0)
        md.pieslice([SS - rad * 2, SS - rad * 2, SS, SS], 0, 90, fill=255)

    img.paste(base_img, (0, 0), mask)
    d = ImageDraw.Draw(img)

    # Warm sculpted sandstone/gold edge trim with highlight + recessed ink edge
    trim_col = (242, 168, 72, 255)
    trim_hi = (255, 222, 146, 255)
    trim_sh = (122, 66, 22, 255)
    tw = 16
    # Clip trim cleanly to the rounded wall silhouette so zero stray corner sliver appears
    trim_layer = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    td = ImageDraw.Draw(trim_layer)
    if "t" in edges:
        x0 = rad if round_corner == "tl" else 0
        x1 = SS - rad if round_corner == "tr" else SS
        td.rectangle([x0, 0, x1, tw], fill=trim_col)
        td.line([x0, 2, x1, 2], fill=trim_hi, width=3)
        td.line([x0, tw - 1, x1, tw - 1], fill=trim_sh, width=3)
    if "b" in edges:
        x0 = rad if round_corner == "bl" else 0
        x1 = SS - rad if round_corner == "br" else SS
        td.rectangle([x0, SS - tw, x1, SS], fill=trim_col)
        td.line([x0, SS - tw + 1, x1, SS - tw + 1], fill=trim_hi, width=3)
        td.line([x0, SS - 2, x1, SS - 2], fill=trim_sh, width=3)
    if "l" in edges:
        y0 = rad if round_corner == "tl" else 0
        y1 = SS - rad if round_corner == "bl" else SS
        td.rectangle([0, y0, tw, y1], fill=trim_col)
        td.line([2, y0, 2, y1], fill=trim_hi, width=3)
        td.line([tw - 1, y0, tw - 1, y1], fill=trim_sh, width=3)
    if "r" in edges:
        y0 = rad if round_corner == "tr" else 0
        y1 = SS - rad if round_corner == "br" else SS
        td.rectangle([SS - tw, y0, SS, y1], fill=trim_col)
        td.line([SS - tw + 1, y0, SS - tw + 1, y1], fill=trim_hi, width=3)
        td.line([SS - 2, y0, SS - 2, y1], fill=trim_sh, width=3)

    if round_corner == "tl":
        td.arc([0, 0, rad * 2, rad * 2], 180, 270, fill=trim_col, width=tw + 4)
        td.arc([3, 3, rad * 2 - 3, rad * 2 - 3], 180, 270, fill=trim_hi, width=3)
    elif round_corner == "tr":
        td.arc([SS - rad * 2, 0, SS, rad * 2], 270, 360, fill=trim_col, width=tw + 4)
        td.arc([SS - rad * 2 + 3, 3, SS - 3, rad * 2 - 3], 270, 360, fill=trim_hi, width=3)
    elif round_corner == "bl":
        td.arc([0, SS - rad * 2, rad * 2, SS], 90, 180, fill=trim_col, width=tw + 4)
        td.arc([3, SS - rad * 2 + 3, rad * 2 - 3, SS - 3], 90, 180, fill=trim_sh, width=3)
    elif round_corner == "br":
        td.arc([SS - rad * 2, SS - rad * 2, SS, SS], 0, 90, fill=trim_col, width=tw + 4)
        td.arc([SS - rad * 2 + 3, SS - rad * 2 + 3, SS - 3, SS - 3], 0, 90, fill=trim_sh, width=3)

    clipped_trim = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    clipped_trim.paste(trim_layer, (0, 0), mask)
    img = Image.alpha_composite(img, clipped_trim)

    return img


def make_medallion_wall(base_img: Image.Image, ovals: list[tuple[int, int, int, int]]) -> Image.Image:
    img = base_img.copy()
    d = ImageDraw.Draw(img)
    for (x0, y0, x1, y1) in ovals:
        # Outer dark carved rim
        d.ellipse([x0 - 8, y0 - 8, x1 + 8, y1 + 8], fill=(64, 24, 18, 255))
        # Warm bevelled brass/terracotta boss
        d.ellipse([x0, y0, x1, y1], fill=(214, 128, 56, 255))
        d.ellipse([x0 + 10, y0 + 10, x1 - 14, y1 - 14], fill=(246, 184, 96, 255))
        d.ellipse([x0 + 16, y0 + 16, x1 - 24, y1 - 24], fill=(255, 224, 152, 255))
        # Recessed dark eyelet
        cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
        rr = min(x1 - x0, y1 - y0) // 6
        d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(112, 46, 24, 255))
    return img


def make_mirror_wall() -> Image.Image:
    xx, yy = make_grid(SS)
    # Bevelled silver-blue glass mirror tile
    diag = (xx * 0.6 + yy * 0.8)
    sheen = np.exp(-((diag - 0.15) ** 2) * 14.0) * 0.55 + np.exp(-((diag + 0.35) ** 2) * 28.0) * 0.35
    r = 112 + sheen * 130 + yy * 20
    g = 148 + sheen * 100 + yy * 24
    b = 188 + sheen * 65 + yy * 18
    arr = np.stack([np.clip(r, 0, 255), np.clip(g, 0, 255), np.clip(b, 0, 255)], axis=-1).astype(np.uint8)
    img = Image.fromarray(np.dstack([arr, np.full((SS, SS), 255, dtype=np.uint8)]), "RGBA")
    d = ImageDraw.Draw(img)
    d.rectangle([6, 6, SS - 6, SS - 6], outline=(232, 244, 255, 255), width=12)
    d.rectangle([18, 18, SS - 18, SS - 18], outline=(62, 86, 118, 255), width=6)
    return img


# ---------------------------------------------------------------------------
# 2. Earth & Moss Tiles
# ---------------------------------------------------------------------------

def make_earth(variant: int) -> Image.Image:
    noise = tileable_fbm(SS, freq=3.0, seed=30 + variant * 17)
    micro = grain_noise(SS, amp=5.5, seed=60 + variant * 13)
    base = np.array([124.0, 74.0, 38.0] if variant == 1 else [112.0, 66.0, 34.0], dtype=np.float32)
    yy, xx = np.meshgrid(np.linspace(0, 1, SS, dtype=np.float32), np.linspace(0, 1, SS, dtype=np.float32), indexing="ij")
    strata = np.sin((yy * 5.0 + noise * 0.45) * math.tau) * 8.0
    arr = base[None, None, :] * (1.0 + noise[:, :, None] * 0.14) + strata[:, :, None] + micro
    # Subtle soft bevel lip so tiles read cleanly
    edge = np.minimum(np.minimum(xx, 1.0 - xx), np.minimum(yy, 1.0 - yy))
    ao = np.clip(edge / 0.05, 0.72, 1.0)
    arr = np.clip(arr * ao[:, :, None], 0, 255).astype(np.uint8)
    img = Image.fromarray(np.dstack([arr, np.full((SS, SS), 255, dtype=np.uint8)]), "RGBA")
    d = ImageDraw.Draw(img)

    r_loc = np.random.default_rng(700 + variant * 31)
    # Smooth rounded subterranean pebbles with highlight + drop shadow
    for _ in range(18):
        px = int(r_loc.integers(24, SS - 24))
        py = int(r_loc.integers(24, SS - 24))
        rx = int(r_loc.integers(10, 26))
        ry = int(r_loc.integers(8, 19))
        shade = int(r_loc.integers(-18, 22))
        d.ellipse([px - rx + 3, py - ry + 4, px + rx + 3, py + ry + 4], fill=(44, 24, 12, 130))
        d.ellipse([px - rx, py - ry, px + rx, py + ry], fill=(142 + shade, 108 + shade, 82 + shade, 255))
        d.ellipse([px - rx + 4, py - ry + 3, px + rx // 3, py], fill=(198 + shade // 2, 166 + shade // 2, 134 + shade // 2, 180))
    return img


def make_earth_mesh() -> Image.Image:
    # Tactile emerald moss & woven organic vine cushion
    noise = tileable_fbm(SS, freq=4.0, seed=88)
    micro = grain_noise(SS, amp=5.0, seed=112)
    base = np.array([34.0, 122.0, 56.0], dtype=np.float32)
    arr = base[None, None, :] * (1.0 + noise[:, :, None] * 0.20) + micro
    arr = np.clip(arr, 0, 255).astype(np.uint8)
    img = Image.fromarray(np.dstack([arr, np.full((SS, SS), 255, dtype=np.uint8)]), "RGBA")
    d = ImageDraw.Draw(img)
    # Diagonal leafy vine weave
    for offset in range(-SS, SS * 2, 48):
        d.line([(offset, 0), (offset + SS, SS)], fill=(20, 74, 34, 180), width=12)
        d.line([(offset - 3, 0), (offset + SS - 3, SS)], fill=(86, 186, 98, 190), width=5)
        d.line([(offset, SS), (offset + SS, 0)], fill=(22, 82, 38, 160), width=10)
        d.line([(offset + 3, SS), (offset + SS + 3, 0)], fill=(96, 202, 104, 170), width=4)
    # Tiny bright clover/moss tufts
    r_loc = np.random.default_rng(512)
    for _ in range(28):
        px, py = int(r_loc.integers(14, SS - 14)), int(r_loc.integers(14, SS - 14))
        rad = int(r_loc.integers(6, 13))
        d.ellipse([px - rad, py - rad, px + rad, py + rad], fill=(74, 178, 86, 210))
        d.ellipse([px - rad + 2, py - rad + 2, px, py], fill=(152, 232, 132, 190))
    return img


# ---------------------------------------------------------------------------
# 3. Sculpted 3D Diorama Props
# ---------------------------------------------------------------------------

def make_rock() -> Image.Image:
    """Organic craggy mossy granite boulder (zero checkerboard!)."""
    xx, yy = make_grid(SS)
    r2 = xx * xx + yy * yy
    n1 = tileable_fbm(SS, freq=1.8, seed=14)
    n2 = tileable_fbm(SS, freq=3.6, seed=27)
    n3 = tileable_fbm(SS, freq=7.0, seed=41)
    # Perturbed silhouette radius for organic carved boulder shape
    ang = np.arctan2(yy, xx)
    sil_r = 0.80 + 0.055 * np.sin(ang * 3.0 + 0.7) + 0.035 * np.cos(ang * 5.0 - 1.1) + 0.025 * np.sin(ang * 7.0 + 2.3)
    dist = np.sqrt(r2)
    mask = dist < sil_r
    zz = np.sqrt(np.clip(sil_r * sil_r - r2, 0.0, 1.0))

    # Smooth analytical sphere base normal blended with organic multi-octave bump (no center pinch!)
    bump = n1 * 0.14 + n2 * 0.06 + n3 * 0.025
    by, bx = np.gradient(bump)
    nx = (xx / np.maximum(sil_r, 0.2)) - bx * 14.0
    ny = (yy / np.maximum(sil_r, 0.2)) + by * 14.0
    nz = np.maximum(0.28, zz / np.maximum(sil_r, 0.2))
    nl = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-6
    nx /= nl; ny /= nl; nz /= nl

    diff_k = np.clip(nx * KEY_L[0] + ny * KEY_L[1] + nz * KEY_L[2], 0.0, 1.0)
    diff_f = np.clip(nx * FILL_L[0] + ny * FILL_L[1] + nz * FILL_L[2], 0.0, 1.0)
    rim = np.clip(nx * RIM_L[0] + ny * RIM_L[1] + nz * RIM_L[2], 0.0, 1.0) ** 3

    hx, hy, hz = KEY_L + np.array([0, 0, 1], dtype=np.float32)
    hl = math.sqrt(float(hx * hx + hy * hy + hz * hz))
    spec = np.clip(nx * (hx / hl) + ny * (hy / hl) + nz * (hz / hl), 0.0, 1.0) ** 18

    # Warm granite base + soft moss patches along upper-left crown
    cracks = np.clip((-n2 - 0.18) * 2.8, 0.0, 0.55)
    moss = np.clip((yy * 0.7 + n1 * 0.65 - 0.25) * 2.2, 0.0, 1.0) * 0.58
    stone = np.stack([
        142.0 + n1 * 24.0 - cracks * 68.0,
        132.0 + n1 * 20.0 - cracks * 62.0,
        118.0 + n1 * 18.0 - cracks * 54.0,
    ], axis=-1)
    moss_col = np.array([78.0, 128.0, 62.0], dtype=np.float32)
    albedo = stone * (1.0 - moss[:, :, None]) + moss_col * moss[:, :, None]

    light = 0.28 + diff_k * 0.88 + diff_f * 0.22 + rim * 0.22
    col = albedo * light[:, :, None] + spec[:, :, None] * np.array([255, 240, 210]) * 0.24

    # Soft anti-aliased silhouette alpha
    alpha = np.clip((sil_r - dist) / 0.025, 0.0, 1.0)
    rgba = np.dstack([np.clip(col, 0, 255).astype(np.uint8), (alpha * 255).astype(np.uint8)])
    return Image.fromarray(rgba, "RGBA")


def make_diamond() -> Image.Image:
    """Translucent faceted sapphire ice-crystal gem with brilliant internal caustic glow."""
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = SS // 2, SS // 2
    top = (cx, 26)
    bot = (cx, SS - 26)
    left = (40, cy)
    right = (SS - 40, cy)
    mid_l = (cx - 64, cy)
    mid_r = (cx + 64, cy)
    crown_l = (cx - 48, cy - 58)
    crown_r = (cx + 48, cy - 58)
    pav_l = (cx - 42, cy + 56)
    pav_r = (cx + 42, cy + 56)

    # Outer soft cyan aura
    aura = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ad = ImageDraw.Draw(aura)
    ad.polygon([top, right, bot, left], fill=(70, 215, 255, 110))
    img = Image.alpha_composite(img, aura.filter(ImageFilter.GaussianBlur(14)))
    d = ImageDraw.Draw(img)

    # Crisp luminous crystal facets
    facets = [
        ([top, crown_l, left], (196, 244, 255, 255)),
        ([top, mid_l, crown_l], (238, 252, 255, 255)),
        ([top, mid_r, mid_l], (148, 224, 255, 255)),
        ([top, crown_r, mid_r], (102, 186, 246, 255)),
        ([top, right, crown_r], (68, 148, 228, 255)),
        ([left, crown_l, mid_l], (122, 208, 255, 255)),
        ([right, mid_r, crown_r], (44, 118, 206, 255)),
        ([left, mid_l, pav_l], (72, 154, 232, 255)),
        ([left, pav_l, bot], (48, 112, 198, 255)),
        ([mid_l, mid_r, pav_r, pav_l], (98, 198, 252, 255)),
        ([pav_l, pav_r, bot], (56, 134, 222, 255)),
        ([mid_r, right, pav_r], (38, 98, 182, 255)),
        ([pav_r, right, bot], (28, 72, 148, 255)),
    ]
    for pts, col in facets:
        d.polygon(pts, fill=col)
        d.line(pts + [pts[0]], fill=(224, 248, 255, 110), width=2)

    # Subtle outer outline & sparkling star glint
    d.polygon([top, right, bot, left], outline=(24, 58, 118, 190), width=5)
    gx, gy = cx - 42, cy - 52
    d.polygon([(gx, gy - 26), (gx + 6, gy - 6), (gx + 26, gy), (gx + 6, gy + 6),
               (gx, gy + 26), (gx - 6, gy + 6), (gx - 26, gy), (gx - 6, gy - 6)],
              fill=(255, 255, 255, 245))
    return img


def make_safe() -> Image.Image:
    """Miniature cast-iron riveted bank vault with brass trim and combination dial."""
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([18, 18, SS - 18, SS - 18], radius=34, fill=(52, 58, 70, 255), outline=(22, 26, 34, 255), width=8)
    d.rounded_rectangle([32, 32, SS - 32, SS - 32], radius=24, fill=(78, 86, 102, 255), outline=(146, 158, 182, 255), width=5)
    d.rounded_rectangle([54, 54, SS - 54, SS - 54], radius=16, fill=(58, 66, 80, 255), outline=(32, 36, 46, 255), width=6)

    # Corner brass rivets
    for rx, ry in [(44, 44), (SS - 44, 44), (44, SS - 44), (SS - 44, SS - 44)]:
        d.ellipse([rx - 10, ry - 10, rx + 10, ry + 10], fill=(196, 154, 62, 255), outline=(72, 50, 14, 255), width=3)
        d.ellipse([rx - 5, ry - 6, rx, ry - 1], fill=(255, 232, 162, 255))

    # Hinges on right
    for hy in (106, SS - 106):
        d.rounded_rectangle([SS - 66, hy - 22, SS - 40, hy + 22], radius=6, fill=(214, 168, 72, 255), outline=(76, 52, 14, 255), width=3)

    # Brass combination wheel
    cx, cy = SS // 2 + 12, SS // 2
    d.ellipse([cx - 64, cy - 64, cx + 64, cy + 64], fill=(32, 36, 44, 255))
    d.ellipse([cx - 56, cy - 56, cx + 56, cy + 56], fill=(224, 182, 82, 255), outline=(88, 62, 16, 255), width=5)
    d.ellipse([cx - 38, cy - 38, cx + 38, cy + 38], fill=(48, 54, 64, 255))
    for k in range(8):
        a = k * math.tau / 8
        ex = cx + int(math.cos(a) * 52)
        ey = cy + int(math.sin(a) * 52)
        d.line([(cx, cy), (ex, ey)], fill=(238, 198, 102, 255), width=7)
    d.ellipse([cx - 18, cy - 18, cx + 18, cy + 18], fill=(255, 224, 134, 255), outline=(88, 62, 16, 255), width=4)

    # Brass lever handle
    d.rounded_rectangle([84, cy - 54, 108, cy + 54], radius=10, fill=(236, 192, 88, 255), outline=(82, 56, 12, 255), width=4)
    d.line([92, cy - 42, 92, cy + 36], fill=(255, 240, 178, 255), width=4)
    return img


def make_key() -> Image.Image:
    """Antique gleaming gold skeleton key."""
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    gold = (232, 184, 52, 255)
    gold_hi = (255, 236, 146, 255)
    gold_sh = (128, 86, 16, 255)
    # Tilted key via offscreen draw
    raw = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    rd = ImageDraw.Draw(raw)
    # Shaft
    rd.rounded_rectangle([144, 170, 326, 214], radius=16, fill=gold, outline=gold_sh, width=5)
    rd.line([156, 182, 314, 182], fill=gold_hi, width=6)
    # Teeth
    rd.rounded_rectangle([264, 206, 288, 260], radius=6, fill=gold, outline=gold_sh, width=4)
    rd.rounded_rectangle([296, 206, 320, 278], radius=6, fill=gold, outline=gold_sh, width=4)
    # Bow ring
    rd.ellipse([48, 122, 184, 262], fill=gold, outline=gold_sh, width=6)
    rd.arc([62, 136, 170, 248], 190, 320, fill=gold_hi, width=8)
    rd.ellipse([86, 160, 146, 224], fill=(0, 0, 0, 0), outline=gold_sh, width=5)
    return raw.rotate(34, resample=Image.Resampling.BICUBIC)


def make_egg(cracked: bool) -> Image.Image:
    """Matte speckled storybook dinosaur egg (`cracked` reveals glowing monster eyes!)."""
    xx, yy = make_grid(SS)
    # Egg silhouette narrower at top
    taper = 1.0 - 0.19 * yy
    px = xx / (0.64 * taper)
    py = yy / 0.82
    d2 = px * px + py * py
    mask = d2 < 1.0
    zz = np.sqrt(np.clip(1.0 - d2, 0.0, 1.0))

    nx = px * 0.85
    ny = py * 0.72
    nz = zz
    nl = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-6
    nx /= nl; ny /= nl; nz /= nl

    diff_k = np.clip(nx * KEY_L[0] + ny * KEY_L[1] + nz * KEY_L[2], 0.0, 1.0)
    rim = np.clip(nx * RIM_L[0] + ny * RIM_L[1] + nz * RIM_L[2], 0.0, 1.0) ** 3

    base = np.array([242.0, 228.0, 198.0], dtype=np.float32)
    light = 0.42 + diff_k * 0.68 + rim * 0.18
    col = base[None, None, :] * light[:, :, None]

    alpha = np.clip((1.0 - np.sqrt(d2)) / 0.03, 0.0, 1.0)
    rgba = np.dstack([np.clip(col, 0, 255).astype(np.uint8), (alpha * 255).astype(np.uint8)])
    img = Image.fromarray(rgba, "RGBA")
    d = ImageDraw.Draw(img)

    # Warm sage-green & terracotta speckles
    spots = [(146, 130, 16), (222, 160, 20), (168, 256, 22), (242, 240, 14), (126, 210, 15), (212, 110, 12)]
    for sx, sy, sr in spots:
        d.ellipse([sx - sr, sy - sr, sx + sr, sy + sr], fill=(122, 158, 98, 175))

    if cracked:
        # Jagged crack + dark gap + glowing amber monster eyes peeking out!
        crack = [(84, 214), (132, 184), (164, 220), (204, 178), (240, 222), (288, 194)]
        d.polygon([(84, 202), (132, 172), (164, 206), (204, 166), (240, 208), (288, 182),
                   (294, 212), (240, 238), (204, 198), (164, 238), (132, 204), (80, 228)],
                  fill=(24, 34, 28, 255))
        d.line(crack, fill=(255, 244, 218, 200), width=4)
        for ex in (160, 224):
            d.ellipse([ex - 14, 196 - 10, ex + 14, 196 + 10], fill=(255, 224, 72, 255))
            d.ellipse([ex - 5, 196 - 6, ex + 5, 196 + 6], fill=(28, 18, 12, 255))
    return img


def make_skull() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    # Subtle warm danger aura
    aura = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ImageDraw.Draw(aura).ellipse([56, 48, SS - 56, SS - 48], fill=(255, 72, 52, 90))
    img = Image.alpha_composite(img, aura.filter(ImageFilter.GaussianBlur(18)))
    d = ImageDraw.Draw(img)

    # Cranium + cheekbones + jaw
    d.ellipse([66, 42, SS - 66, 266], fill=(238, 228, 210, 255), outline=(66, 54, 44, 255), width=7)
    d.rounded_rectangle([108, 226, SS - 108, 336], radius=28, fill=(224, 212, 192, 255), outline=(66, 54, 44, 255), width=7)
    # Soft crown highlight
    d.ellipse([104, 62, 224, 144], fill=(255, 250, 238, 180))
    # Hollow sockets + glowing amber-crimson pupils
    for ex in (142, SS - 142):
        d.ellipse([ex - 38, 146, ex + 38, 226], fill=(32, 22, 24, 255))
        d.ellipse([ex - 16, 172, ex + 16, 204], fill=(255, 92, 56, 255))
        d.ellipse([ex - 7, 180, ex + 7, 194], fill=(255, 232, 134, 255))
    # Nose cavity
    d.polygon([(SS // 2, 214), (SS // 2 - 18, 256), (SS // 2 + 18, 256)], fill=(38, 28, 28, 255))
    # Teeth lines
    for tx in (138, 168, 192, 216, 246):
        d.line([(tx, 276), (tx, 326)], fill=(58, 46, 38, 255), width=6)
    return img


def make_spirit(frame: int) -> Image.Image:
    """Glowing turquoise-aqua Pixar lantern wisp."""
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    sway = -14 if frame == 0 else 14
    aura = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ad = ImageDraw.Draw(aura)
    ad.ellipse([54 + sway // 2, 54, SS - 54 + sway // 2, SS - 54], fill=(56, 232, 255, 190))
    img = Image.alpha_composite(img, aura.filter(ImageFilter.GaussianBlur(28)))
    d = ImageDraw.Draw(img)
    cx, cy = SS // 2 + sway // 2, SS // 2 - 12
    # Flowing ghost tail
    d.polygon([(cx - 82, cy + 16), (cx + 82, cy + 16), (cx + 58 - sway, SS - 42),
               (cx, cy + 116), (cx - 58 - sway, SS - 36)], fill=(120, 242, 255, 220))
    d.ellipse([cx - 86, cy - 84, cx + 86, cy + 78], fill=(168, 250, 255, 255))
    d.ellipse([cx - 56, cy - 58, cx + 56, cy + 48], fill=(238, 255, 255, 255))
    for ex in (cx - 30, cx + 30):
        d.ellipse([ex - 16, cy - 16, ex + 16, cy + 20], fill=(18, 48, 72, 255))
        d.ellipse([ex - 6, cy - 10, ex + 4, cy], fill=(255, 255, 255, 255))
    return img


def make_crown() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    pts = [(48, 286), (34, 134), (118, 206), (192, 92), (266, 206), (350, 134), (336, 286)]
    d.polygon(pts, fill=(246, 194, 48, 255), outline=(104, 68, 12, 255), width=7)
    d.rounded_rectangle([42, 264, 342, 316], radius=12, fill=(230, 172, 36, 255), outline=(104, 68, 12, 255), width=7)
    for (jx, jy, c) in [(192, 290, (240, 48, 78, 255)), (112, 290, (56, 202, 255, 255)), (272, 290, (78, 224, 112, 255))]:
        d.ellipse([jx - 16, jy - 16, jx + 16, jy + 16], fill=c, outline=(255, 240, 180, 255), width=3)
    for (px, py) in [(34, 130), (192, 86), (350, 130)]:
        d.ellipse([px - 18, py - 18, px + 18, py + 18], fill=(255, 232, 132, 255), outline=(104, 68, 12, 255), width=5)
    return img


def make_cage() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for x in range(44, SS - 30, 56):
        d.rounded_rectangle([x - 10, 20, x + 10, SS - 20], radius=6, fill=(138, 148, 166, 255), outline=(34, 38, 48, 255), width=4)
        d.line([x - 3, 28, x - 3, SS - 28], fill=(214, 224, 238, 255), width=3)
    for y in (36, SS // 2, SS - 36):
        d.rounded_rectangle([20, y - 14, SS - 20, y + 14], radius=7, fill=(116, 126, 144, 255), outline=(30, 34, 42, 255), width=4)
    return img


def make_fungus() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    aura = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ImageDraw.Draw(aura).ellipse([42, 54, SS - 42, 258], fill=(120, 255, 168, 110))
    img = Image.alpha_composite(img, aura.filter(ImageFilter.GaussianBlur(18)))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([140, 204, 244, 342], radius=28, fill=(224, 214, 186, 255), outline=(66, 56, 38, 255), width=6)
    d.pieslice([34, 60, SS - 34, 344], 180, 360, fill=(64, 198, 112, 255), outline=(24, 82, 46, 255), width=7)
    for sx, sy, sr in [(116, 134, 22), (206, 108, 26), (278, 152, 18), (156, 184, 15)]:
        d.ellipse([sx - sr, sy - sr, sx + sr, sy + sr], fill=(224, 255, 184, 240))
    return img


def make_transporter() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    aura = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ImageDraw.Draw(aura).ellipse([28, 28, SS - 28, SS - 28], fill=(192, 72, 255, 175))
    img = Image.alpha_composite(img, aura.filter(ImageFilter.GaussianBlur(18)))
    d = ImageDraw.Draw(img)
    for r, col in [(148, (112, 34, 186, 255)), (116, (176, 72, 255, 255)), (84, (92, 212, 255, 255)), (48, (240, 252, 255, 255))]:
        d.ellipse([SS // 2 - r, SS // 2 - r, SS // 2 + r, SS // 2 + r], fill=col)
    d.ellipse([SS // 2 - 150, SS // 2 - 150, SS // 2 + 150, SS // 2 + 150], outline=(246, 206, 102, 255), width=12)
    return img


def make_timebomb() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse([54, 102, SS - 54, SS - 34], fill=(42, 46, 56, 255), outline=(14, 16, 22, 255), width=8)
    d.ellipse([96, 134, 178, 202], fill=(116, 128, 148, 180))
    d.rounded_rectangle([162, 68, 222, 114], radius=10, fill=(148, 156, 172, 255), outline=(30, 34, 42, 255), width=5)
    d.line([(192, 68), (222, 36), (260, 48)], fill=(196, 152, 86, 255), width=12)
    d.ellipse([240, 24, 294, 78], fill=(255, 198, 52, 255))
    d.ellipse([254, 38, 280, 64], fill=(255, 248, 210, 255))
    return img


def make_time_capsule() -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    aura = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ImageDraw.Draw(aura).ellipse([44, 44, SS - 44, SS - 44], fill=(255, 214, 96, 120))
    img = Image.alpha_composite(img, aura.filter(ImageFilter.GaussianBlur(16)))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([100, 36, SS - 100, 72], radius=12, fill=(214, 168, 62, 255), outline=(88, 60, 14, 255), width=5)
    d.rounded_rectangle([100, SS - 72, SS - 100, SS - 36], radius=12, fill=(214, 168, 62, 255), outline=(88, 60, 14, 255), width=5)
    d.polygon([(118, 72), (266, 72), (212, 192), (266, 312), (118, 312), (172, 192)],
              fill=(172, 232, 255, 215), outline=(64, 118, 158, 255), width=6)
    d.polygon([(140, 124), (244, 124), (192, 186)], fill=(255, 208, 76, 255))
    d.polygon([(192, 224), (246, 304), (138, 304)], fill=(255, 208, 76, 255))
    return img


def make_explosion(scale: float) -> Image.Image:
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = SS // 2, SS // 2
    layers = [
        (int(142 * scale), (248, 92, 28, 210)),
        (int(108 * scale), (255, 182, 42, 240)),
        (int(64 * scale), (255, 246, 196, 255)),
    ]
    for r, col in layers:
        pts = []
        for k in range(16):
            a = k * math.tau / 16
            rad = r * (1.0 if k % 2 == 0 else 0.62)
            pts.append((cx + int(math.cos(a) * rad), cy + int(math.sin(a) * rad)))
        d.polygon(pts, fill=col)
    return img.filter(ImageFilter.GaussianBlur(3))


# ---------------------------------------------------------------------------
# 4. Matte Storybook Characters (Repton 13 poses + Monster 3 poses)
# ---------------------------------------------------------------------------

def draw_matte_capsule(d: ImageDraw.ImageDraw, ax, ay, bx, by, r, base, hi, sh, outline):
    """Draws a rounded matte-velvet storybook limb/capsule with subtle key-light shading."""
    # Dark outer rim
    d.line([(ax, ay), (bx, by)], fill=outline, width=int(r * 2 + 8))
    d.ellipse([ax - r - 4, ay - r - 4, ax + r + 4, ay + r + 4], fill=outline)
    d.ellipse([bx - r - 4, by - r - 4, bx + r + 4, by + r + 4], fill=outline)
    # Shadow fill
    d.line([(ax, ay), (bx, by)], fill=sh, width=int(r * 2))
    d.ellipse([ax - r, ay - r, ax + r, ay + r], fill=sh)
    d.ellipse([bx - r, by - r, bx + r, by + r], fill=sh)
    # Main matte body slightly shifted up-left
    d.line([(ax - 3, ay - 3), (bx - 3, by - 3)], fill=base, width=int(r * 1.72))
    d.ellipse([ax - r * 0.86 - 2, ay - r * 0.86 - 2, ax + r * 0.86 - 2, ay + r * 0.86 - 2], fill=base)
    d.ellipse([bx - r * 0.86 - 2, by - r * 0.86 - 2, bx + r * 0.86 - 2, by + r * 0.86 - 2], fill=base)
    # Soft matte catchlight
    d.line([(ax - r * 0.3, ay - r * 0.3), (bx - r * 0.3, by - r * 0.3)], fill=hi, width=max(3, int(r * 0.42)))


def make_repton_pose(pose: str) -> Image.Image:
    """Matte-velvet Pixar-proportioned storybook Repton character (13 poses)."""
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    ink = (22, 34, 28, 255)
    skin = (74, 168, 72, 255)
    skin_hi = (132, 214, 114, 255)
    skin_sh = (42, 108, 44, 255)
    tunic = (46, 92, 198, 255)
    tunic_hi = (98, 148, 238, 255)
    tunic_sh = (26, 52, 128, 255)
    belt = (108, 66, 30, 255)
    brass = (242, 194, 62, 255)
    boot = (44, 62, 118, 255)

    cx = 192
    bob = 0
    l_arm = ((140, 196), (92, 246))
    r_arm = ((244, 196), (292, 246))
    l_leg = ((166, 280), (144, 344))
    r_leg = ((218, 280), (240, 344))
    eye_dx = 0
    facing_back = False

    if pose == "look_left":
        eye_dx = -10
    elif pose == "look_right":
        eye_dx = 10
    elif pose.startswith("walk_right_"):
        k = int(pose[-1])
        stride = [28, 10, -28, -10][k - 1]
        bob = [0, -8, 0, -8][k - 1]
        eye_dx = 12
        l_arm = ((156, 198 + bob), (156 - stride, 254 + bob))
        r_arm = ((228, 198 + bob), (228 + stride, 254 + bob))
        l_leg = ((176, 280 + bob), (176 + stride, 344))
        r_leg = ((208, 280 + bob), (208 - stride, 344))
    elif pose.startswith("walk_left_"):
        k = int(pose[-1])
        stride = [28, 10, -28, -10][k - 1]
        bob = [0, -8, 0, -8][k - 1]
        eye_dx = -12
        l_arm = ((156, 198 + bob), (156 + stride, 254 + bob))
        r_arm = ((228, 198 + bob), (228 - stride, 254 + bob))
        l_leg = ((176, 280 + bob), (176 - stride, 344))
        r_leg = ((208, 280 + bob), (208 + stride, 344))
    elif pose == "climb_left":
        facing_back = True
        l_arm = ((146, 194), (104, 126))
        r_arm = ((238, 194), (278, 174))
        l_leg = ((168, 280), (144, 344))
        r_leg = ((216, 280), (242, 316))
    elif pose == "climb_right":
        facing_back = True
        l_arm = ((146, 194), (106, 174))
        r_arm = ((238, 194), (280, 126))
        l_leg = ((168, 280), (142, 316))
        r_leg = ((216, 280), (240, 344))

    # Legs & boots
    draw_matte_capsule(d, l_leg[0][0], l_leg[0][1], l_leg[1][0], l_leg[1][1], 19, tunic, tunic_hi, tunic_sh, ink)
    draw_matte_capsule(d, r_leg[0][0], r_leg[0][1], r_leg[1][0], r_leg[1][1], 19, tunic, tunic_hi, tunic_sh, ink)
    for (fx, fy) in (l_leg[1], r_leg[1]):
        d.ellipse([fx - 26, fy - 14, fx + 26, fy + 22], fill=boot, outline=ink, width=5)

    # Arms & hands
    draw_matte_capsule(d, l_arm[0][0], l_arm[0][1], l_arm[1][0], l_arm[1][1], 16, skin, skin_hi, skin_sh, ink)
    draw_matte_capsule(d, r_arm[0][0], r_arm[0][1], r_arm[1][0], r_arm[1][1], 16, skin, skin_hi, skin_sh, ink)
    for (hx, hy) in (l_arm[1], r_arm[1]):
        d.ellipse([hx - 20, hy - 20, hx + 20, hy + 20], fill=skin, outline=ink, width=4)

    # Torso tunic + leather belt + embossed brass buckle
    d.rounded_rectangle([cx - 56, 178 + bob, cx + 56, 290 + bob], radius=36, fill=tunic_sh, outline=ink, width=6)
    d.rounded_rectangle([cx - 50, 182 + bob, cx + 44, 278 + bob], radius=32, fill=tunic)
    d.ellipse([cx - 38, 192 + bob, cx + 16, 232 + bob], fill=tunic_hi)
    d.rounded_rectangle([cx - 54, 248 + bob, cx + 54, 272 + bob], radius=6, fill=belt, outline=ink, width=4)
    d.rounded_rectangle([cx - 18, 244 + bob, cx + 18, 276 + bob], radius=6, fill=brass, outline=(88, 60, 12, 255), width=4)

    # Expressive round dinosaur head
    hy = 114 + bob
    # Dorsal head crest spines (charming storybook detail)
    for (sx, sy) in [(cx - 24, hy - 64), (cx, hy - 74), (cx + 24, hy - 64)]:
        d.ellipse([sx - 12, sy - 12, sx + 12, sy + 12], fill=(224, 152, 54, 255), outline=ink, width=4)
    d.ellipse([cx - 72, hy - 62, cx + 72, hy + 68], fill=skin_sh, outline=ink, width=6)
    d.ellipse([cx - 66, hy - 58, cx + 60, hy + 56], fill=skin)
    d.ellipse([cx - 46, hy - 48, cx + 18, hy - 4], fill=skin_hi)

    if not facing_back:
        # Friendly lighter muzzle & smile
        d.ellipse([cx - 42 + eye_dx // 2, hy + 2, cx + 42 + eye_dx // 2, hy + 54], fill=(128, 206, 108, 255))
        d.arc([cx - 26 + eye_dx // 2, hy + 18, cx + 26 + eye_dx // 2, hy + 46], 15, 165, fill=ink, width=5)
        # Large expressive Pixar storybook eyes
        for ex in (cx - 28 + eye_dx, cx + 28 + eye_dx):
            d.ellipse([ex - 20, hy - 34, ex + 20, hy + 12], fill=(252, 252, 250, 255), outline=ink, width=4)
            px = ex + (eye_dx // 3)
            d.ellipse([px - 10, hy - 20, px + 10, hy + 4], fill=(34, 72, 148, 255))
            d.ellipse([px - 6, hy - 15, px + 6, hy - 1], fill=(16, 20, 28, 255))
            d.ellipse([px - 6, hy - 18, px + 1, hy - 11], fill=(255, 255, 255, 255))
    return img


def make_monster_pose(pose: str) -> Image.Image:
    """Stout, charmingly grumpy matte-storybook cavern Monster (3 poses)."""
    img = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    ink = (22, 34, 22, 255)
    body = (52, 148, 66, 255)
    body_hi = (108, 198, 96, 255)
    body_sh = (30, 88, 40, 255)
    belly = (232, 204, 118, 255)
    horn = (242, 232, 202, 255)

    cx = 192
    l_up = pose == "left_hand"
    r_up = pose == "right_hand"
    l_hand = (92, 108 if l_up else 242)
    r_hand = (292, 108 if r_up else 242)

    # Legs
    draw_matte_capsule(d, 152, 272, 138, 342, 22, body, body_hi, body_sh, ink)
    draw_matte_capsule(d, 232, 272, 246, 342, 22, body, body_hi, body_sh, ink)
    # Arms
    draw_matte_capsule(d, 118, 194, l_hand[0], l_hand[1], 19, body, body_hi, body_sh, ink)
    draw_matte_capsule(d, 266, 194, r_hand[0], r_hand[1], 19, body, body_hi, body_sh, ink)
    # Tiny horns
    d.polygon([(128, 106), (104, 48), (158, 90)], fill=horn, outline=ink, width=5)
    d.polygon([(256, 106), (280, 48), (226, 90)], fill=horn, outline=ink, width=5)
    # Round plump body
    d.ellipse([cx - 88, 86, cx + 88, 304], fill=body_sh, outline=ink, width=6)
    d.ellipse([cx - 82, 92, cx + 76, 290], fill=body)
    d.ellipse([cx - 60, 108, cx + 18, 174], fill=body_hi)
    # Ridged warm cream belly
    d.ellipse([cx - 48, 198, cx + 48, 286], fill=belly, outline=(136, 108, 42, 255), width=4)
    for ry in (224, 248, 270):
        d.arc([cx - 40, ry - 10, cx + 40, ry + 12], 10, 170, fill=(148, 118, 48, 255), width=3)
    # Expressive amber eyes + cute jagged grin
    for ex in (cx - 32, cx + 32):
        d.ellipse([ex - 19, 126, ex + 19, 166], fill=(255, 224, 82, 255), outline=ink, width=4)
        d.ellipse([ex - 8, 136, ex + 8, 156], fill=(28, 18, 18, 255))
        d.ellipse([ex - 6, 138, ex, 144], fill=(255, 255, 255, 255))
    d.rounded_rectangle([cx - 40, 172, cx + 40, 196], radius=10, fill=(92, 24, 28, 255), outline=ink, width=4)
    for tx in (cx - 24, cx, cx + 24):
        d.polygon([(tx - 7, 174), (tx + 7, 174), (tx, 188)], fill=(252, 248, 232, 255))
    return img


def build_contact_sheet(names: list[str], out_path: Path) -> None:
    cols = 6
    rows = (len(names) + cols - 1) // cols
    cw, ch = 208, 222
    bg = Image.new("RGBA", (cols * cw, rows * ch), (0x12, 0x18, 0x24, 255))
    d = ImageDraw.Draw(bg)
    for i, name in enumerate(names):
        im = Image.open(OUT_DIR / f"{name}.png").convert("RGBA")
        c, r = i % cols, i // cols
        x, y = c * cw, r * ch
        bg.paste(im, (x + 8, y + 6), im)
        d.text((x + 8, y + 202), name[:22], fill=(210, 228, 244, 255))
    bg.convert("RGB").save(out_path, "PNG")
    print(f"Wrote contact sheet: {out_path}")


def main() -> None:
    brick_base = render_brick_base(warm_gold=False)
    ashlar_base = render_ashlar_base()
    gold_bricks = render_brick_base(warm_gold=True)

    # Brick walls (9)
    brick_specs = [
        ("wall_brick_tl", "tl", "tl"), ("wall_brick_tr", "tr", "tr"),
        ("wall_brick_bl", "bl", "bl"), ("wall_brick_br", "br", "br"),
        ("wall_brick_l", "l", None), ("wall_brick_r", "r", None),
        ("wall_brick_t", "t", None), ("wall_brick_b", "b", None),
        ("wall_brick_center", "", None), ("wall_brick_block", "tblr", None),
    ]
    for name, edges, corner in brick_specs:
        save_img(make_wall_tile(brick_base, edges, corner), name)

    # Solid ashlar walls (9)
    solid_specs = [
        ("wall_solid_tl", "tl", "tl"), ("wall_solid_tr", "tr", "tr"),
        ("wall_solid_bl", "bl", "bl"), ("wall_solid_br", "br", "br"),
        ("wall_solid_l", "l", None), ("wall_solid_r", "r", None),
        ("wall_solid_t", "t", None), ("wall_solid_b", "b", None),
        ("wall_solid_center", "", None),
    ]
    for name, edges, corner in solid_specs:
        save_img(make_wall_tile(ashlar_base, edges, corner), name)

    # Decorative walls
    save_img(make_wall_tile(gold_bricks, ""), "wall_yellow_bricks")
    save_img(make_medallion_wall(brick_base, [(28, 28, 176, 176), (208, 28, 356, 176),
                                              (28, 208, 176, 356), (208, 208, 356, 356)]), "wall_four_circles")
    save_img(make_medallion_wall(brick_base, [(36, 32, 348, 176), (36, 208, 348, 352)]), "wall_two_ovals_h")
    save_img(make_medallion_wall(brick_base, [(32, 36, 176, 348), (208, 36, 352, 348)]), "wall_two_ovals_v")
    save_img(make_mirror_wall(), "r3_wall_mirror")

    # Earth & moss
    save_img(make_earth(1), "earth_1")
    save_img(make_earth(2), "earth_2")
    save_img(make_earth_mesh(), "earth_mesh")

    # Sculpted props
    save_img(make_rock(), "rock")
    save_img(make_diamond(), "diamond")
    save_img(make_safe(), "safe")
    save_img(make_key(), "key")
    save_img(make_egg(False), "egg")
    save_img(make_egg(True), "egg_cracked")
    save_img(make_skull(), "r3_skull")
    save_img(make_spirit(0), "r3_spirit_1")
    save_img(make_spirit(1), "r3_spirit_2")
    save_img(make_crown(), "r3_crown")
    save_img(make_cage(), "r3_cage")
    save_img(make_fungus(), "r3_fungus")
    save_img(make_transporter(), "r3_transporter")
    save_img(make_timebomb(), "r3_timebomb")
    save_img(make_time_capsule(), "r3_time_capsule")
    save_img(make_explosion(0.42), "explosion_small")
    save_img(make_explosion(0.72), "explosion_medium")
    save_img(make_explosion(0.98), "explosion_big")

    # Matte storybook characters
    repton_poses = [
        ("repton_stand", "stand"),
        ("repton_stand_look_left", "look_left"),
        ("repton_stand_look_right", "look_right"),
        ("repton_climb_left", "climb_left"),
        ("repton_climb_right", "climb_right"),
        ("repton_walk_right_1", "walk_right_1"),
        ("repton_walk_right_2", "walk_right_2"),
        ("repton_walk_right_3", "walk_right_3"),
        ("repton_walk_right_4", "walk_right_4"),
        ("repton_walk_left_1", "walk_left_1"),
        ("repton_walk_left_2", "walk_left_2"),
        ("repton_walk_left_3", "walk_left_3"),
        ("repton_walk_left_4", "walk_left_4"),
    ]
    for filename, pose in repton_poses:
        save_img(make_repton_pose(pose), filename)

    save_img(make_monster_pose("stand"), "monster_standing")
    save_img(make_monster_pose("left_hand"), "monster_left_hand")
    save_img(make_monster_pose("right_hand"), "monster_right_hand")

    all_count = len(list(OUT_DIR.glob("*.png")))
    print(f"Generated {all_count} diorama sprites in {OUT_DIR}")

    showcase = [
        "wall_brick_tl", "wall_brick_center", "wall_solid_tl", "wall_yellow_bricks", "wall_four_circles", "r3_wall_mirror",
        "earth_1", "earth_2", "earth_mesh", "rock", "diamond", "safe",
        "key", "egg", "egg_cracked", "r3_skull", "r3_spirit_1", "r3_crown",
        "r3_cage", "r3_fungus", "r3_transporter", "r3_timebomb", "r3_time_capsule", "explosion_big",
        "repton_stand", "repton_walk_right_1", "repton_walk_right_3", "repton_climb_left", "monster_standing", "monster_left_hand",
    ]
    build_contact_sheet(showcase, Path("/tmp/repton_pixar_contact.png"))


if __name__ == "__main__":
    main()
