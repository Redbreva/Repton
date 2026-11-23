#!/usr/bin/env python3
"""Generate 4x Hi-Res (128x128) comic-book illustrated sprites and screen banners for BBC Repton.

Inspired by the 1985 Superior Software Repton & Repton 2 promotional artwork in
`reference/bbc-micro-repton/repton_flyer.jpg` and `images.jpeg`:
bold hand-inked black outlines, cel-shaded highlights, terracotta brickwork,
craggy boulders, faceted crystal diamonds, golden eggs, scaly green monsters,
riveted steel safes, and the chrome-blue REPTON logo in a stepped brick frame.
"""

import math
import os
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SPRITES_DIR = os.path.join(ROOT, "assets", "sprites")
SCREENS_DIR = os.path.join(ROOT, "assets", "screens")

SS = 256  # Supersampled canvas (downsampled to 128x128 with LANCZOS)
OUT = 128

INK = (22, 18, 24, 255)
YELLOW_TRIM = (232, 136, 38, 255)  # Warm amber-orange bevel trim
YELLOW_HI = (248, 178, 86, 255)


def new_canvas():
    return Image.new("RGBA", (SS, SS), (0, 0, 0, 0))


def save_sprite(img, name):
    os.makedirs(SPRITES_DIR, exist_ok=True)
    out = img.resize((OUT, OUT), Image.Resampling.LANCZOS)
    out.save(os.path.join(SPRITES_DIR, name))


# ---------------------------------------------------------------------------
# Brick & Wall Tiles (0x00 .. 0x16)
# ---------------------------------------------------------------------------

def draw_brick_pattern(d, x0, y0, x1, y1, brick_col=(208, 62, 42, 255), hi_col=(236, 102, 72, 255), sh_col=(142, 34, 24, 255), mortar=(238, 220, 192, 255)):
    """Seamlessly tileable fine-scale brickwork (8 rows x 4 bricks per tile, matching BBC Repton scale)."""
    d.rectangle([x0, y0, x1, y1], fill=mortar)
    rows = 8
    cols = 4
    rh = (y1 - y0) / rows
    bw = (x1 - x0) / cols
    for r in range(rows):
        ry0 = int(round(y0 + r * rh))
        ry1 = int(round(y0 + (r + 1) * rh))
        offset = int(round(bw * 0.5)) if (r % 2 == 1) else 0
        for c in range(-1, cols + 1):
            bx0 = int(round(x0 + c * bw + offset))
            bx1 = int(round(bx0 + bw))
            ix0 = bx0 + 2
            ix1 = bx1 - 2
            iy0 = ry0 + 2
            iy1 = ry1 - 2
            if ix1 > ix0 + 3 and iy1 > iy0 + 3:
                d.rectangle([ix0, iy0, ix1, iy1], fill=brick_col, outline=INK, width=2)
                d.line([ix0 + 3, iy0 + 3, ix1 - 3, iy0 + 3], fill=hi_col, width=2)
                d.line([ix0 + 3, iy1 - 3, ix1 - 3, iy1 - 3], fill=sh_col, width=2)


def make_wall_tile(is_brick, edges, round_corner=None):
    """Create a wall/brick tile with optional yellow border edges ('l','r','t','b') and rounded corner."""
    img = new_canvas()
    d = ImageDraw.Draw(img)

    # Create mask if rounded corner
    mask = Image.new("L", (SS, SS), 255)
    md = ImageDraw.Draw(mask)
    rad = 96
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

    fill_img = new_canvas()
    fd = ImageDraw.Draw(fill_img)
    if is_brick:
        draw_brick_pattern(fd, 0, 0, SS, SS)
    else:
        # Seamless solid crimson-terracotta block (no internal border box so adjacent tiles join invisibly)
        fd.rectangle([0, 0, SS, SS], fill=(198, 48, 36, 255))
        for i in range(0, SS, 16):
            fd.line([0, i, SS, i], fill=(208, 56, 42, 255), width=2)

    # Apply rounded mask
    img.paste(fill_img, (0, 0), mask)
    d = ImageDraw.Draw(img)

    # Slimmer warm amber-orange outer border trim + crisp ink outline
    bw = 11
    if "l" in edges:
        y_start = rad if round_corner == "tl" else 0
        y_end = SS - rad if round_corner == "bl" else SS
        d.rectangle([0, y_start, bw, y_end], fill=YELLOW_TRIM)
        d.line([0, y_start, 0, y_end], fill=INK, width=4)
        d.line([bw, y_start, bw, y_end], fill=INK, width=3)
    if "r" in edges:
        y_start = rad if round_corner == "tr" else 0
        y_end = SS - rad if round_corner == "br" else SS
        d.rectangle([SS - bw, y_start, SS, y_end], fill=YELLOW_TRIM)
        d.line([SS - 1, y_start, SS - 1, y_end], fill=INK, width=4)
        d.line([SS - bw, y_start, SS - bw, y_end], fill=INK, width=3)
    if "t" in edges:
        x_start = rad if round_corner == "tl" else 0
        x_end = SS - rad if round_corner == "tr" else SS
        d.rectangle([x_start, 0, x_end, bw], fill=YELLOW_TRIM)
        d.line([x_start, 0, x_end, 0], fill=INK, width=4)
        d.line([x_start, bw, x_end, bw], fill=INK, width=3)
    if "b" in edges:
        x_start = rad if round_corner == "bl" else 0
        x_end = SS - rad if round_corner == "br" else SS
        d.rectangle([x_start, SS - bw, x_end, SS], fill=YELLOW_TRIM)
        d.line([x_start, SS - 1, x_end, SS - 1], fill=INK, width=4)
        d.line([x_start, SS - bw, x_end, SS - bw], fill=INK, width=3)

    # Rounded corner amber-orange arc
    if round_corner == "tl":
        d.arc([2, 2, rad * 2 - 2, rad * 2 - 2], 180, 270, fill=YELLOW_TRIM, width=bw)
        d.arc([0, 0, rad * 2, rad * 2], 180, 270, fill=INK, width=4)
        d.arc([bw, bw, rad * 2 - bw, rad * 2 - bw], 180, 270, fill=INK, width=3)
    elif round_corner == "tr":
        d.arc([SS - rad * 2 + 2, 2, SS - 2, rad * 2 - 2], 270, 360, fill=YELLOW_TRIM, width=bw)
        d.arc([SS - rad * 2, 0, SS, rad * 2], 270, 360, fill=INK, width=4)
        d.arc([SS - rad * 2 + bw, bw, SS - bw, rad * 2 - bw], 270, 360, fill=INK, width=3)
    elif round_corner == "bl":
        d.arc([2, SS - rad * 2 + 2, rad * 2 - 2, SS - 2], 90, 180, fill=YELLOW_TRIM, width=bw)
        d.arc([0, SS - rad * 2, rad * 2, SS], 90, 180, fill=INK, width=4)
        d.arc([bw, SS - rad * 2 + bw, rad * 2 - bw, SS - bw], 90, 180, fill=INK, width=3)
    elif round_corner == "br":
        d.arc([SS - rad * 2 + 2, SS - rad * 2 + 2, SS - 2, SS - 2], 0, 90, fill=YELLOW_TRIM, width=bw)
        d.arc([SS - rad * 2, SS - rad * 2, SS, SS], 0, 90, fill=INK, width=4)
        d.arc([SS - rad * 2 + bw, SS - rad * 2 + bw, SS - bw, SS - bw], 0, 90, fill=INK, width=3)

    return img


def make_yellow_bricks():
    img = new_canvas()
    d = ImageDraw.Draw(img)
    mortar = (196, 178, 148, 255)
    brick_col = (202, 154, 58, 255)   # Toned-down warm golden ochre / sandstone
    hi_col = (238, 204, 114, 255)     # Crisp warm top/left bevel highlight
    sh_col = (132, 88, 24, 255)       # Deeper amber-brown bottom/right bevel shadow
    d.rectangle([0, 0, SS, SS], fill=mortar)
    rows = 8
    cols = 4
    rh = SS / rows
    bw = SS / cols
    for r in range(rows):
        ry0 = int(round(r * rh))
        ry1 = int(round((r + 1) * rh))
        offset = int(round(bw * 0.5)) if (r % 2 == 1) else 0
        for c in range(-1, cols + 1):
            bx0 = int(round(c * bw + offset))
            bx1 = int(round(bx0 + bw))
            ix0 = bx0 + 2
            ix1 = bx1 - 2
            iy0 = ry0 + 2
            iy1 = ry1 - 2
            if ix1 > ix0 + 3 and iy1 > iy0 + 3:
                # Subtle natural per-brick tonal variation
                delta = ((r * 7 + c * 13) % 5 - 2) * 5
                bc = (
                    max(0, min(255, brick_col[0] + delta)),
                    max(0, min(255, brick_col[1] + delta)),
                    max(0, min(255, brick_col[2] + delta // 2)),
                    255,
                )
                d.rectangle([ix0, iy0, ix1, iy1], fill=bc, outline=INK, width=2)
                # Top + left highlight bevel
                d.line([ix0 + 3, iy0 + 3, ix1 - 3, iy0 + 3], fill=hi_col, width=3)
                d.line([ix0 + 3, iy0 + 3, ix0 + 3, iy1 - 4], fill=hi_col, width=2)
                # Bottom + right shadow bevel
                d.line([ix0 + 3, iy1 - 3, ix1 - 3, iy1 - 3], fill=sh_col, width=3)
                d.line([ix1 - 3, iy0 + 4, ix1 - 3, iy1 - 3], fill=sh_col, width=2)
    return img


def squircle_points(cx, cy, rx, ry, power=3.6, wobble=2.2, phase=0.0, n=72):
    """Generate a slightly irregular hand-crafted squircle polygon."""
    pts = []
    for i in range(n):
        t = i * 2.0 * math.pi / n
        ct, st = math.cos(t), math.sin(t)
        sx = math.copysign(abs(ct) ** (2.0 / power), ct)
        sy = math.copysign(abs(st) ** (2.0 / power), st)
        jitter = wobble * (
            0.55 * math.sin(t * 5.0 + phase)
            + 0.30 * math.cos(t * 9.0 - phase * 1.7)
            + 0.15 * math.sin(t * 13.0 + phase * 2.3)
        )
        pts.append((cx + sx * (rx + jitter), cy + sy * (ry + jitter)))
    return pts


def draw_squircle_frame(img, bricks, shapes, rim_px=11):
    """Mask fine brickwork into organic squircle/oval shapes with hand-crafted yellow trim."""
    mask = Image.new("L", (SS, SS), 0)
    md = ImageDraw.Draw(mask)
    for cx, cy, rx, ry, power, phase in shapes:
        outer = squircle_points(cx, cy, rx, ry, power=power, wobble=2.0, phase=phase)
        md.polygon(outer, fill=255)

    img.paste(bricks, (0, 0), mask)
    d = ImageDraw.Draw(img)
    for cx, cy, rx, ry, power, phase in shapes:
        outer = squircle_points(cx, cy, rx, ry, power=power, wobble=2.0, phase=phase)
        inner = squircle_points(cx, cy, rx - rim_px, ry - rim_px, power=power, wobble=1.8, phase=phase)
        # Yellow border ring (fill outer with yellow, re-paste inner bricks)
        ring = new_canvas()
        rd = ImageDraw.Draw(ring)
        rd.polygon(outer, fill=YELLOW_TRIM)
        inner_mask = Image.new("L", (SS, SS), 0)
        ImageDraw.Draw(inner_mask).polygon(inner, fill=255)
        ring.paste(bricks, (0, 0), inner_mask)
        img.alpha_composite(ring)
        d = ImageDraw.Draw(img)
        # Hand-inked outer & inner outlines
        for poly, w in ((outer, 3), (inner, 2)):
            for i in range(len(poly)):
                d.line([poly[i], poly[(i + 1) % len(poly)]], fill=INK, width=w)


def make_four_circles():
    """Four tightly-packed organic brick squircles touching edge-to-edge (0..128..256)."""
    img = new_canvas()
    bricks = new_canvas()
    draw_brick_pattern(ImageDraw.Draw(bricks), 0, 0, SS, SS)
    shapes = [
        (64, 64, 64, 64, 3.6, 0.3),
        (192, 64, 64, 64, 3.6, 1.7),
        (64, 192, 64, 64, 3.6, 3.1),
        (192, 192, 64, 64, 3.6, 4.5),
    ]
    draw_squircle_frame(img, bricks, shapes, rim_px=7)
    return img


def make_two_ovals(vertical=True):
    """Two tightly-packed organic brick squircle-ovals touching edge-to-edge."""
    img = new_canvas()
    bricks = new_canvas()
    draw_brick_pattern(ImageDraw.Draw(bricks), 0, 0, SS, SS)
    if vertical:
        shapes = [
            (64, 128, 64, 128, 3.8, 0.5),
            (192, 128, 64, 128, 3.8, 2.2),
        ]
    else:
        shapes = [
            (128, 64, 128, 64, 3.8, 0.9),
            (128, 192, 128, 64, 3.8, 2.7),
        ]
    draw_squircle_frame(img, bricks, shapes, rim_px=7)
    return img


# ---------------------------------------------------------------------------
# Earth Tiles (0x18, 0x19, 0x1A)
# ---------------------------------------------------------------------------

def make_earth_variant(seed_offset=0):
    """Rich deep earthy-brown underground soil (Earth 1 & Earth 2 share the same cohesive style)."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    # Deep rich cavern umber/terracotta soil (dark enough to contrast with bricks, rocks, Repton)
    d.rectangle([0, 0, SS, SS], fill=(128, 76, 42, 255))
    # Subtle horizontal soil strata (seamless across tile boundaries)
    for y in range(12, SS, 32):
        d.rectangle([0, y, SS, y + 10], fill=(108, 60, 32, 255))
        d.line([0, y, SS, y], fill=(78, 42, 22, 255), width=3)
    # Organic soil clods & pebbles (slightly shifted between Earth 1 & Earth 2 to avoid repetition)
    base_pebbles = [
        (34, 26, 11, (158, 98, 56, 255)),
        (132, 20, 9, (92, 50, 26, 255)),
        (214, 42, 10, (154, 94, 52, 255)),
        (76, 90, 12, (96, 54, 28, 255)),
        (184, 84, 9, (162, 104, 60, 255)),
        (30, 152, 10, (94, 52, 26, 255)),
        (126, 146, 13, (156, 96, 54, 255)),
        (220, 158, 9, (88, 48, 24, 255)),
        (64, 216, 11, (152, 92, 50, 255)),
        (172, 222, 12, (92, 50, 26, 255)),
    ]
    for px, py, pr, col in base_pebbles:
        x = (px + seed_offset * 47) % (SS - 24) + 12
        y = (py + seed_offset * 29) % (SS - 24) + 12
        d.ellipse([x - pr, y - pr // 2, x + pr, y + pr // 2], fill=col, outline=(66, 36, 18, 255), width=3)
    # Fine soil speckles
    for i in range(28):
        sx = (i * 53 + seed_offset * 37 + 17) % SS
        sy = (i * 97 + seed_offset * 61 + 11) % SS
        scol = (168, 110, 66, 255) if (i % 2 == 0) else (76, 40, 20, 255)
        d.ellipse([sx - 3, sy - 2, sx + 3, sy + 2], fill=scol)
    return img


def make_earth_1():
    return make_earth_variant(0)


def make_earth_2():
    return make_earth_variant(1)


def make_earth_mesh():
    """Lush emerald woven moss/mesh earth."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, SS, SS], fill=(44, 134, 66, 255))
    for i in range(-SS, SS * 2, 24):
        d.line([i, 0, i + SS, SS], fill=(28, 96, 46, 255), width=6)
        d.line([i, SS, i + SS, 0], fill=(82, 186, 98, 255), width=4)
    for y in range(12, SS, 24):
        for x in range(12, SS, 24):
            d.rectangle([x - 3, y - 3, x + 3, y + 3], fill=(144, 226, 124, 255))
    return img


# ---------------------------------------------------------------------------
# Interactive Objects: Rock, Diamond, Safe, Key, Egg, Cracked Egg
# ---------------------------------------------------------------------------

def make_rock():
    """Craggy hand-inked round boulder with warm yellow sunlight highlight (repton_flyer.jpg)."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    # Outer craggy boulder silhouette
    pts = []
    cx, cy = 128, 128
    for i in range(24):
        ang = i * 2 * math.pi / 24
        r = 108 + (6 * math.sin(i * 3.1) + 4 * math.cos(i * 5.3))
        pts.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
    d.polygon(pts, fill=(92, 74, 54, 255), outline=INK)
    # Thick outline
    for i in range(len(pts)):
        d.line([pts[i], pts[(i + 1) % len(pts)]], fill=INK, width=8)
    # Dark shadow crescent on upper-left
    d.pieslice([26, 26, 230, 230], 115, 315, fill=(64, 50, 38, 255))
    # Bright golden-yellow sunlight patch on bottom-right (signature flyer look!)
    d.pieslice([34, 34, 222, 222], 325, 105, fill=(238, 198, 54, 255))
    d.ellipse([96, 104, 212, 210], fill=(246, 214, 84, 255))
    d.ellipse([64, 56, 178, 168], fill=(116, 92, 66, 255))
    # Craggy comic ink cracks & rock facets
    d.line([(68, 84), (108, 104), (96, 144), (128, 166)], fill=INK, width=6)
    d.line([(108, 104), (154, 92), (186, 118)], fill=INK, width=5)
    d.line([(134, 52), (144, 78)], fill=INK, width=5)
    d.line([(54, 152), (82, 168)], fill=INK, width=5)
    # Re-stroke outer ring cleanly
    for i in range(len(pts)):
        d.line([pts[i], pts[(i + 1) % len(pts)]], fill=INK, width=9)
    return img


def make_diamond():
    """Crisp faceted translucent crystal diamond (repton_flyer.jpg)."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    top = (128, 18)
    right = (232, 128)
    bottom = (128, 238)
    left = (24, 128)
    # Outer facets
    d.polygon([top, right, bottom, left], fill=(224, 244, 255, 255), outline=INK)
    # Shaded inner facets
    d.polygon([top, (176, 102), (128, 128), (80, 102)], fill=(255, 255, 255, 255))
    d.polygon([left, (80, 102), (128, 128), (82, 158)], fill=(176, 216, 248, 255))
    d.polygon([right, (176, 102), (128, 128), (174, 158)], fill=(142, 194, 242, 255))
    d.polygon([bottom, (82, 158), (128, 128), (174, 158)], fill=(116, 174, 234, 255))
    # Facet ink lines
    facet_col = (34, 62, 118, 255)
    d.line([left, right], fill=facet_col, width=4)
    d.line([top, bottom], fill=facet_col, width=4)
    d.line([top, (80, 102), left], fill=facet_col, width=4)
    d.line([top, (176, 102), right], fill=facet_col, width=4)
    d.line([bottom, (82, 158), left], fill=facet_col, width=4)
    d.line([bottom, (174, 158), right], fill=facet_col, width=4)
    # Bold outer diamond outline
    d.polygon([top, right, bottom, left], outline=INK)
    for a, b in [(top, right), (right, bottom), (bottom, left), (left, top)]:
        d.line([a, b], fill=INK, width=8)
    # Specular star sparkle
    sx, sy = 96, 84
    d.line([(sx - 18, sy), (sx + 18, sy)], fill=(255, 255, 255, 255), width=6)
    d.line([(sx, sy - 18), (sx, sy + 18)], fill=(255, 255, 255, 255), width=6)
    return img


def make_safe():
    """Riveted steel-grey vault door (repton_flyer.jpg)."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([16, 16, 240, 240], radius=16, fill=(146, 158, 170, 255), outline=INK, width=8)
    d.rounded_rectangle([36, 36, 220, 220], radius=10, fill=(176, 188, 200, 255), outline=(66, 74, 84, 255), width=6)
    # Hinges on left
    for hy in (64, 172):
        d.rectangle([18, hy, 42, hy + 24], fill=(96, 106, 118, 255), outline=INK, width=4)
    # Combination dial on right
    cx, cy = 152, 128
    d.ellipse([cx - 38, cy - 38, cx + 38, cy + 38], fill=(82, 92, 104, 255), outline=INK, width=6)
    d.ellipse([cx - 22, cy - 22, cx + 22, cy + 22], fill=(224, 232, 240, 255), outline=INK, width=4)
    for ang in range(0, 360, 45):
        rad = math.radians(ang)
        d.line([(cx + 12 * math.cos(rad), cy + 12 * math.sin(rad)),
                (cx + 30 * math.cos(rad), cy + 30 * math.sin(rad))], fill=INK, width=4)
    # Handle bar
    d.rounded_rectangle([68, 108, 92, 148], radius=6, fill=(238, 198, 62, 255), outline=INK, width=4)
    # Corner rivets
    for rx in (48, 208):
        for ry in (48, 208):
            d.ellipse([rx - 6, ry - 6, rx + 6, ry + 6], fill=(96, 104, 114, 255), outline=INK, width=3)
    return img


def make_key():
    """Ornate golden-brass skeleton key with crimson emblem."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    gold = (248, 204, 48, 255)
    gold_sh = (196, 138, 22, 255)
    gold_hi = (255, 244, 152, 255)
    # Key bow (top ring)
    d.ellipse([72, 20, 184, 120], fill=gold, outline=INK, width=8)
    d.ellipse([98, 44, 158, 96], fill=(208, 52, 38, 255), outline=INK, width=6)
    d.ellipse([114, 58, 142, 82], fill=(0, 0, 0, 0), outline=INK, width=4)
    # Key shaft
    d.rounded_rectangle([112, 112, 144, 236], radius=10, fill=gold, outline=INK, width=8)
    d.line([122, 122, 122, 224], fill=gold_hi, width=5)
    # Key teeth
    d.rectangle([140, 166, 194, 190], fill=gold, outline=INK, width=7)
    d.rectangle([140, 202, 182, 226], fill=gold_sh, outline=INK, width=7)
    return img


def make_egg(cracked=False):
    """Golden giant egg (and jagged cracked egg from repton_flyer.jpg)."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    # Egg polygon (tapered at top, fuller at bottom)
    pts = []
    for i in range(48):
        t = i * 2 * math.pi / 48
        x = 128 + (82 * math.sin(t)) * (1.0 + 0.14 * math.cos(t))
        y = 132 - 106 * math.cos(t)
        pts.append((x, y))
    d.polygon(pts, fill=(248, 208, 46, 255))
    # Shading & highlight
    d.ellipse([66, 46, 130, 124], fill=(255, 242, 142, 255))
    d.arc([44, 34, 212, 232], 350, 120, fill=(212, 152, 24, 255), width=22)
    # Outline
    for i in range(len(pts)):
        d.line([pts[i], pts[(i + 1) % len(pts)]], fill=INK, width=9)
    if cracked:
        # Bold jagged zig-zag cracks
        crack1 = [(52, 126), (86, 108), (110, 136), (144, 104), (170, 138), (206, 116)]
        crack2 = [(110, 136), (102, 168), (126, 190)]
        crack3 = [(144, 104), (156, 74)]
        d.line(crack1, fill=INK, width=9, joint="curve")
        d.line(crack2, fill=INK, width=7)
        d.line(crack3, fill=INK, width=6)
    return img


# ---------------------------------------------------------------------------
# Ferocious Reptile Monster (3 poses)
# ---------------------------------------------------------------------------

def make_monster(pose="stand"):
    """Scaly green toothy reptile monster inspired by repton_flyer.jpg."""
    img = new_canvas()
    d = ImageDraw.Draw(img)
    green = (48, 178, 62, 255)
    green_dark = (28, 124, 42, 255)
    belly = (234, 224, 72, 255)

    # Legs
    d.rounded_rectangle([62, 174, 106, 236], radius=16, fill=green_dark, outline=INK, width=7)
    d.rounded_rectangle([150, 174, 194, 236], radius=16, fill=green_dark, outline=INK, width=7)
    # Claws on feet
    for fx in (66, 84, 154, 172):
        d.polygon([(fx, 236), (fx + 8, 248), (fx + 16, 236)], fill=(245, 245, 235, 255), outline=INK)

    # Arms based on pose
    l_up = pose == "left"
    r_up = pose == "right"
    if l_up:
        d.polygon([(70, 126), (26, 66), (48, 48), (88, 106)], fill=green, outline=INK)
        d.line([(70, 126), (26, 66), (48, 48), (88, 106)], fill=INK, width=7)
    else:
        d.polygon([(70, 126), (24, 156), (38, 176), (82, 148)], fill=green, outline=INK)
        d.line([(70, 126), (24, 156), (38, 176), (82, 148)], fill=INK, width=7)

    if r_up:
        d.polygon([(186, 126), (230, 66), (208, 48), (168, 106)], fill=green, outline=INK)
        d.line([(186, 126), (230, 66), (208, 48), (168, 106)], fill=INK, width=7)
    else:
        d.polygon([(186, 126), (232, 156), (218, 176), (174, 148)], fill=green, outline=INK)
        d.line([(186, 126), (232, 156), (218, 176), (174, 148)], fill=INK, width=7)

    # Spiky torso + head
    d.ellipse([54, 34, 202, 198], fill=green, outline=INK, width=8)
    # Yellow scaly belly
    d.ellipse([86, 114, 170, 192], fill=belly, outline=INK, width=5)
    for sy in (134, 154, 172):
        d.arc([96, sy - 6, 160, sy + 12], 0, 180, fill=green_dark, width=4)

    # Big expressive fierce eyes
    d.ellipse([78, 52, 122, 92], fill=(255, 255, 255, 255), outline=INK, width=6)
    d.ellipse([134, 52, 178, 92], fill=(255, 255, 255, 255), outline=INK, width=6)
    d.ellipse([96, 66, 114, 84], fill=INK)
    d.ellipse([142, 66, 160, 84], fill=INK)
    # Angry brows
    d.line([(74, 48), (122, 60)], fill=INK, width=7)
    d.line([(182, 48), (134, 60)], fill=INK, width=7)

    # Wide toothy mouth with fangs
    d.chord([78, 86, 178, 126], 0, 180, fill=(148, 24, 32, 255), outline=INK, width=6)
    for tx in (94, 116, 138, 156):
        d.polygon([(tx, 106), (tx + 6, 120), (tx + 12, 106)], fill=(255, 255, 255, 255), outline=INK)

    return img


# ---------------------------------------------------------------------------
# Repton Hero (13 poses) — inspired by repton_flyer.jpg & images.jpeg
# ---------------------------------------------------------------------------

def make_repton(pose="stand"):
    """Cute bright-green/blue reptilian hero with expressive eyes & smooth animation."""
    img = new_canvas()
    d = ImageDraw.Draw(img)

    skin = (74, 206, 66, 255)
    skin_hi = (164, 238, 94, 255)
    tunic = (48, 118, 224, 255)
    tunic_hi = (98, 166, 252, 255)
    boots = (34, 86, 184, 255)

    # Determine facing & limb angles
    facing = 0  # 0=front, +1=right, -1=left
    arm_l = 0
    arm_r = 0
    leg_step = 0
    eye_dx = 0

    if pose == "stand":
        pass
    elif pose == "look_r":
        eye_dx = 7
    elif pose == "look_l":
        eye_dx = -7
    elif pose == "climb_l":
        arm_l = -1
        arm_r = 1
        leg_step = 1
    elif pose == "climb_r":
        arm_l = 1
        arm_r = -1
        leg_step = -1
    elif pose.startswith("walk_r_"):
        facing = 1
        frame = int(pose[-1])
        leg_step = [26, 10, -10, -26][frame - 1]
    elif pose.startswith("walk_l_"):
        facing = -1
        frame = int(pose[-1])
        leg_step = [26, 10, -10, -26][frame - 1]

    if facing == 0:
        # Front / climbing view
        # Legs & boots
        ly_off = -14 if leg_step > 0 else (10 if leg_step < 0 else 0)
        ry_off = 10 if leg_step > 0 else (-14 if leg_step < 0 else 0)
        d.rounded_rectangle([76, 168 + ly_off, 114, 232 + ly_off], radius=14, fill=boots, outline=INK, width=7)
        d.rounded_rectangle([142, 168 + ry_off, 180, 232 + ry_off], radius=14, fill=boots, outline=INK, width=7)

        # Arms
        if arm_l < 0:
            d.polygon([(78, 124), (28, 64), (50, 48), (94, 108)], fill=skin, outline=INK)
            d.line([(78, 124), (28, 64), (50, 48), (94, 108)], fill=INK, width=7)
        else:
            d.polygon([(78, 124), (34, 164), (54, 180), (92, 144)], fill=skin, outline=INK)
            d.line([(78, 124), (34, 164), (54, 180), (92, 144)], fill=INK, width=7)

        if arm_r < 0:
            d.polygon([(178, 124), (228, 64), (206, 48), (162, 108)], fill=skin, outline=INK)
            d.line([(178, 124), (228, 64), (206, 48), (162, 108)], fill=INK, width=7)
        else:
            d.polygon([(178, 124), (222, 164), (202, 180), (164, 144)], fill=skin, outline=INK)
            d.line([(178, 124), (222, 164), (202, 180), (164, 144)], fill=INK, width=7)

        # Blue tunic torso
        d.rounded_rectangle([72, 104, 184, 186], radius=28, fill=tunic, outline=INK, width=8)
        d.rounded_rectangle([88, 116, 132, 166], radius=14, fill=tunic_hi)
        # Belt
        d.rectangle([76, 152, 180, 168], fill=(248, 212, 52, 255), outline=INK, width=4)

        # Cute rounded lizard head
        d.ellipse([66, 22, 190, 118], fill=skin, outline=INK, width=8)
        d.ellipse([82, 32, 148, 64], fill=skin_hi)
        # Big white eyes
        d.ellipse([82, 44, 124, 86], fill=(255, 255, 255, 255), outline=INK, width=6)
        d.ellipse([132, 44, 174, 86], fill=(255, 255, 255, 255), outline=INK, width=6)
        d.ellipse([96 + eye_dx, 58, 112 + eye_dx, 74], fill=INK)
        d.ellipse([146 + eye_dx, 58, 162 + eye_dx, 74], fill=INK)
        # Friendly smile
        d.arc([98, 74, 158, 106], 15, 165, fill=INK, width=6)
    else:
        # Side-profile walking (draw facing right, then mirror if left)
        # Tail
        d.polygon([(82, 162), (24, 184), (42, 152), (86, 140)], fill=skin, outline=INK)
        d.line([(82, 162), (24, 184), (42, 152), (86, 140)], fill=INK, width=7)
        # Back leg
        d.rounded_rectangle([104 - leg_step, 168, 144 - leg_step, 236], radius=16, fill=(24, 62, 144, 255), outline=INK, width=7)
        # Front leg
        d.rounded_rectangle([108 + leg_step, 168, 150 + leg_step, 236], radius=16, fill=boots, outline=INK, width=7)
        # Torso
        d.rounded_rectangle([80, 102, 172, 184], radius=28, fill=tunic, outline=INK, width=8)
        d.rectangle([84, 150, 168, 166], fill=(248, 212, 52, 255), outline=INK, width=4)
        # Swinging arm
        ax = 148 + leg_step
        d.line([(126, 126), (ax, 146)], fill=skin, width=26)
        d.ellipse([ax - 16, 130, ax + 18, 164], fill=skin, outline=INK, width=7)
        # Head (snout facing right)
        d.ellipse([78, 24, 198, 114], fill=skin, outline=INK, width=8)
        d.ellipse([94, 34, 164, 64], fill=skin_hi)
        # Eye
        d.ellipse([128, 42, 174, 86], fill=(255, 255, 255, 255), outline=INK, width=6)
        d.ellipse([150, 56, 168, 74], fill=INK)
        # Smile
        d.arc([136, 74, 194, 104], 10, 140, fill=INK, width=6)

        if facing < 0:
            img = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)

    return img


# ---------------------------------------------------------------------------
# Explosions (3 frames)
# ---------------------------------------------------------------------------

def make_explosion(scale=1.0):
    img = new_canvas()
    d = ImageDraw.Draw(img)
    cx, cy = 128, 128
    # Outer fiery red starburst
    pts1 = []
    for i in range(20):
        ang = i * 2 * math.pi / 20
        r = (112 if i % 2 == 0 else 58) * scale
        pts1.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
    d.polygon(pts1, fill=(238, 56, 32, 255), outline=INK)
    for i in range(len(pts1)):
        d.line([pts1[i], pts1[(i + 1) % len(pts1)]], fill=INK, width=6)
    # Inner bright orange-yellow starburst
    pts2 = []
    for i in range(16):
        ang = i * 2 * math.pi / 16 + 0.15
        r = (78 if i % 2 == 0 else 38) * scale
        pts2.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
    d.polygon(pts2, fill=(255, 212, 48, 255))
    # White hot core
    cr = int(30 * scale)
    d.ellipse([cx - cr, cy - cr, cx + cr, cy + cr], fill=(255, 252, 224, 255))
    return img


# ---------------------------------------------------------------------------
# Illustrated Screen Banners (REPTON logo + FINISHED banner)
# ---------------------------------------------------------------------------

def load_bold_font(size):
    for path in [
        "/System/Library/Fonts/Supplemental/Impact.ttf",
        "/System/Library/Fonts/Supplemental/Arial Black.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        "/System/Library/Fonts/Helvetica.ttc",
    ]:
        if os.path.exists(path):
            try:
                return ImageFont.truetype(path, size)
            except Exception:
                pass
    return ImageFont.load_default()


def make_repton_logo_banner():
    """Chunky 3D chrome-blue REPTON logo in a stepped red-brick frame (repton_flyer.jpg)."""
    W, H = 768, 196
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Stepped red-orange brick border frame
    d.rounded_rectangle([18, 10, W - 18, H - 10], radius=16, fill=(214, 72, 46, 255), outline=INK, width=6)
    # Stepped side notches (like the flyer!)
    for sy in (34, 84, 134):
        d.rectangle([4, sy, 32, sy + 28], fill=(214, 72, 46, 255), outline=INK, width=5)
        d.rectangle([W - 32, sy, W - 4, sy + 28], fill=(214, 72, 46, 255), outline=INK, width=5)
    # Inner cream-white glowing panel
    d.rounded_rectangle([42, 26, W - 42, H - 26], radius=10, fill=(246, 248, 255, 255), outline=INK, width=5)

    # Render metallic blue-to-white chrome gradient "REPTON" text
    font = load_bold_font(124)
    text = "REPTON"
    bbox = d.textbbox((0, 0), text, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    tx = (W - tw) // 2 - bbox[0]
    ty = (H - th) // 2 - bbox[1] - 2

    # Drop shadow
    d.text((tx + 6, ty + 6), text, font=font, fill=(36, 48, 86, 200))

    # Text mask for chrome gradient
    mask = Image.new("L", (W, H), 0)
    md = ImageDraw.Draw(mask)
    md.text((tx, ty), text, font=font, fill=255)

    grad = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grad)
    y0, y1 = 36, H - 36
    for y in range(y0, y1):
        t = (y - y0) / max(1, y1 - y0)
        if t < 0.45:
            # Deep royal blue to bright sky blue
            k = t / 0.45
            col = (int(28 + 110 * k), int(72 + 120 * k), int(168 + 80 * k), 255)
        elif t < 0.56:
            # Horizon chrome white flash
            col = (242, 248, 255, 255)
        else:
            # Rich steel-blue lower reflection to pale ice
            k = (t - 0.56) / 0.44
            col = (int(58 + 150 * k), int(104 + 124 * k), int(192 + 56 * k), 255)
        gd.line([(0, y), (W, y)], fill=col)

    # Bold ink outline around letters
    for ox in (-4, 0, 4):
        for oy in (-4, 0, 4):
            if ox != 0 or oy != 0:
                d.text((tx + ox, ty + oy), text, font=font, fill=INK)
    img.paste(grad, (0, 0), mask)

    os.makedirs(SCREENS_DIR, exist_ok=True)
    img.save(os.path.join(SCREENS_DIR, "repton_logo.png"))


def make_finished_banner():
    """Celebratory Hi-Res 'REPTON HAS BEEN FINISHED' banner."""
    W, H = 768, 180
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([16, 12, W - 16, H - 12], radius=18, fill=(214, 72, 46, 255), outline=YELLOW_TRIM, width=6)
    d.rounded_rectangle([30, 26, W - 30, H - 26], radius=12, fill=(24, 34, 62, 255), outline=INK, width=4)

    font1 = load_bold_font(62)
    font2 = load_bold_font(44)
    for text, font, cy, col in [
        ("REPTON", font1, 66, (255, 224, 72, 255)),
        ("HAS BEEN FINISHED!", font2, 124, (148, 232, 255, 255)),
    ]:
        bbox = d.textbbox((0, 0), text, font=font)
        tw = bbox[2] - bbox[0]
        th = bbox[3] - bbox[1]
        tx = (W - tw) // 2 - bbox[0]
        ty = cy - th // 2 - bbox[1]
        d.text((tx + 4, ty + 4), text, font=font, fill=INK)
        d.text((tx, ty), text, font=font, fill=col)

    os.makedirs(SCREENS_DIR, exist_ok=True)
    img.save(os.path.join(SCREENS_DIR, "repton_finished.png"))


def main():
    # 1. Walls & Bricks (0x00 .. 0x16)
    save_sprite(make_wall_tile(True, "lt", "tl"), "wall_brick_tl.png")
    save_sprite(make_wall_tile(True, "rt", "tr"), "wall_brick_tr.png")
    save_sprite(make_wall_tile(True, "lb", "bl"), "wall_brick_bl.png")
    save_sprite(make_wall_tile(True, "rb", "br"), "wall_brick_br.png")
    save_sprite(make_wall_tile(True, "l"), "wall_brick_l.png")
    save_sprite(make_wall_tile(True, "r"), "wall_brick_r.png")
    save_sprite(make_wall_tile(True, "t"), "wall_brick_t.png")
    save_sprite(make_wall_tile(True, "b"), "wall_brick_b.png")
    save_sprite(make_wall_tile(True, ""), "wall_brick_center.png")

    save_sprite(make_wall_tile(False, "lt", "tl"), "wall_solid_tl.png")
    save_sprite(make_wall_tile(False, "rt", "tr"), "wall_solid_tr.png")
    save_sprite(make_wall_tile(False, "lb", "bl"), "wall_solid_bl.png")
    save_sprite(make_wall_tile(False, "rb", "br"), "wall_solid_br.png")
    save_sprite(make_wall_tile(False, "l"), "wall_solid_l.png")
    save_sprite(make_wall_tile(False, "r"), "wall_solid_r.png")
    save_sprite(make_wall_tile(False, "t"), "wall_solid_t.png")
    save_sprite(make_wall_tile(False, "b"), "wall_solid_b.png")
    save_sprite(make_wall_tile(False, ""), "wall_solid_center.png")

    save_sprite(make_yellow_bricks(), "wall_yellow_bricks.png")
    save_sprite(make_four_circles(), "wall_four_circles.png")
    save_sprite(make_two_ovals(True), "wall_two_ovals_v.png")
    save_sprite(make_two_ovals(False), "wall_two_ovals_h.png")
    save_sprite(make_wall_tile(True, ""), "wall_brick_block.png")

    # 2. Interactive Objects (0x17 .. 0x1E)
    save_sprite(make_safe(), "safe.png")
    save_sprite(make_earth_1(), "earth_1.png")
    save_sprite(make_earth_2(), "earth_2.png")
    save_sprite(make_earth_mesh(), "earth_mesh.png")
    save_sprite(make_key(), "key.png")
    save_sprite(make_egg(False), "egg.png")
    save_sprite(make_rock(), "rock.png")
    save_sprite(make_diamond(), "diamond.png")

    # 3. Cracked Egg & Monsters
    save_sprite(make_egg(True), "egg_cracked.png")
    save_sprite(make_monster("stand"), "monster_standing.png")
    save_sprite(make_monster("left"), "monster_left_hand.png")
    save_sprite(make_monster("right"), "monster_right_hand.png")

    # 4. Repton (13 poses)
    save_sprite(make_repton("climb_l"), "repton_climb_left.png")
    save_sprite(make_repton("climb_r"), "repton_climb_right.png")
    save_sprite(make_repton("walk_r_1"), "repton_walk_right_1.png")
    save_sprite(make_repton("walk_r_2"), "repton_walk_right_2.png")
    save_sprite(make_repton("walk_r_3"), "repton_walk_right_3.png")
    save_sprite(make_repton("walk_r_4"), "repton_walk_right_4.png")
    save_sprite(make_repton("walk_l_1"), "repton_walk_left_1.png")
    save_sprite(make_repton("walk_l_2"), "repton_walk_left_2.png")
    save_sprite(make_repton("walk_l_3"), "repton_walk_left_3.png")
    save_sprite(make_repton("walk_l_4"), "repton_walk_left_4.png")
    save_sprite(make_repton("stand"), "repton_stand.png")
    save_sprite(make_repton("look_r"), "repton_stand_look_right.png")
    save_sprite(make_repton("look_l"), "repton_stand_look_left.png")

    # 5. Explosions (3 frames)
    save_sprite(make_explosion(1.0), "explosion_big.png")
    save_sprite(make_explosion(0.72), "explosion_medium.png")
    save_sprite(make_explosion(0.46), "explosion_small.png")

    # 6. Screen banners
    make_repton_logo_banner()
    make_finished_banner()

    count = len([f for f in os.listdir(SPRITES_DIR) if f.endswith(".png")])
    print(f"Generated {count} individual 128x128 Hi-Res sprites in {SPRITES_DIR} + 2 banners in {SCREENS_DIR}")


if __name__ == "__main__":
    main()
