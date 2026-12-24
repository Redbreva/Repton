#!/usr/bin/env python3
"""
Draws the Hi-Res titles of both apps at the size the game shows them (1536 x 384), in the style the other
BBC games share: heavy condensed letters with a colour fade, a dark edge and a soft glow, on a dark panel
with a line above and below (BBCGameKit's TitlePanel.ruled).
  - assets/screens/repton_title.png   REPTON +
  - assets/screens/repton2_title.png  REPTON 2

repton_logo.png and repton2_logo.png are v1.0's, which the proof tests are compared with. Leave them alone.
"""

import os

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "screens")
W, H = 1536, 384
S = 2  # drawn at twice the size, then reduced
FONT = "/System/Library/Fonts/Avenir Next Condensed.ttc"


def heavy(size):
    for i in range(20):
        try:
            f = ImageFont.truetype(FONT, size, index=i)
        except OSError:
            break
        if f.getname()[1] == "Heavy":
            return f
    raise SystemExit("Avenir Next Condensed Heavy not found")


def fade(size, y0, y1, stops):
    column = Image.new("RGB", (1, size[1]))
    for y in range(size[1]):
        t = min(max((y - y0) / (y1 - y0), 0), 1)
        for (a, ca), (b, cb) in zip(stops, stops[1:]):
            if t <= b:
                u = (t - a) / (b - a)
                column.putpixel((0, y), tuple(round(255 * (p + (q - p) * u)) for p, q in zip(ca, cb)))
                break
    return column.resize(size)


def title(text, stops, glow, top, bottom):
    w, h = W * S, H * S
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rectangle((0, 28 * S, w, 356 * S), fill=(3, 5, 15, 240))
    d.rectangle((0, 28 * S, w, 36 * S - 1), fill=top)
    d.rectangle((0, 348 * S, w, 356 * S), fill=bottom)

    font, kern = heavy(268 * S), 26 * S
    gap = 58 * S
    widths = [gap if c == " " else font.getlength(c) + kern for c in text]
    cap = font.getbbox("E")
    x, y = (w - sum(widths) + kern) / 2, h / 2 - (cap[1] + cap[3]) / 2
    places = []
    for c, cw in zip(text, widths):
        if c != " ":
            places.append((x, c))
        x += cw

    def mask(stroke):
        m = Image.new("L", (w, h), 0)
        md = ImageDraw.Draw(m)
        for px, c in places:
            md.text((px, y), c, font=font, fill=255, stroke_width=stroke)
        return m

    def lay(m, colour, alpha=1.0):
        layer = Image.new("RGBA", (w, h), colour + (0,)) if isinstance(colour, tuple) else colour.convert("RGBA")
        layer.putalpha(m.point(lambda v: round(v * alpha)))
        img.alpha_composite(layer)

    letters = mask(0)
    lay(mask(12 * S).filter(ImageFilter.GaussianBlur(14 * S)), glow, 0.55)
    lay(mask(12 * S), glow, 0.55)
    lay(mask(7 * S), (5, 8, 14))
    y0, y1 = y + cap[1], y + cap[3]
    fill = fade((w, h), y0, y1, stops)
    cuts = ImageDraw.Draw(fill)
    for k in range(5):
        cy = y1 - (30 + k * 14) * S
        cuts.rectangle((0, cy, w, cy + 3 * S), fill=tuple(round(v * 0.55) for v in fill.getpixel((0, int(cy)))))
    lay(letters, fill)
    edge = ImageChops.subtract(letters, letters.filter(ImageFilter.MinFilter(2 * S + 1)))
    lay(edge, (255, 255, 255), 0.7)
    return img.resize((W, H), Image.Resampling.LANCZOS)


GREEN, YELLOW, RED, CYAN = (0, 235, 70, 255), (255, 226, 60, 255), (240, 60, 48, 255), (60, 220, 255, 255)
title("REPTON+", [(0, (1, 1, 0.86)), (0.36, (0.72, 1, 0.30)), (0.52, (0.10, 0.66, 0.22)), (0.66, (0.98, 0.78, 0.16)),
                  (1, (1, 0.96, 0.62))], (40, 220, 90), YELLOW, GREEN).save(os.path.join(OUT, "repton_title.png"))
title("REPTON 2", [(0, (1, 1, 1)), (0.36, (1, 0.78, 0.36)), (0.52, (0.92, 0.20, 0.16)), (0.66, (0.40, 0.80, 1)),
                   (1, (0.90, 0.98, 1))], (255, 80, 60), RED, CYAN).save(os.path.join(OUT, "repton2_title.png"))
