#!/usr/bin/env python3
"""Generate a 1024x1024 macOS App & Dock icon for BBC Repton 2.

Uses the refined sandstone/ochre yellow brick wall as the background inside a macOS
squircle bezel, a ghostly translucent pink '2' layered between the bricks and Repton,
and a crisp native 512x512 3D Blinn-Phong render of Repton looking right (opposite
direction to Repton+) in the foreground with soft drop shadow.
"""

import os
import sys
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "tools"))

import generate_3d_sprites as g3d
import generate_hires_sprites as ghr

OUT_PNG = os.path.join(ROOT, "assets", "AppIcon2.png")
OUT_256 = os.path.join(ROOT, "assets", "AppIcon2_256.png")
YELLOW_BRICK = os.path.join(ROOT, "assets", "sprites", "wall_yellow_bricks.png")


def load_font(size: int) -> ImageFont.FreeTypeFont:
    for path in (
        "/System/Library/Fonts/Supplemental/Arial Black.ttf",
        "/System/Library/Fonts/Supplemental/Impact.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
    ):
        if os.path.exists(path):
            try:
                return ImageFont.truetype(path, size)
            except Exception:
                pass
    return ImageFont.load_default()


def main():
    W = H = 1024
    pad = 100
    x0, y0, x1, y1 = pad, pad, W - pad, H - pad
    rad = 185

    # 1. Build crisp 1024x1024 tiled yellow brick wall background from wall_yellow_bricks.png
    tile_src = Image.open(YELLOW_BRICK).convert("RGBA").resize((256, 256), Image.Resampling.LANCZOS)
    bg = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for ty in range(0, H, 256):
        for tx in range(0, W, 256):
            bg.paste(tile_src, (tx, ty))

    # Subtle radial vignette so the ghostly pink '2' and 3D Repton pop
    vig = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    vd = ImageDraw.Draw(vig)
    for r in range(520, 120, -8):
        alpha = int(max(0, min(115, (r - 120) * 115 / 400)))
        vd.ellipse(
            [W // 2 - r, H // 2 - r, W // 2 + r, H // 2 + r],
            outline=(26, 16, 22, alpha),
            width=10,
        )
    bg = Image.alpha_composite(bg, vig)

    # 2. Ghostly 50%-transparent pink "2" filling the full inner height between top & bottom borders
    inner_h = (y1 - 28) - (y0 + 28)  # 768px inner height
    # Scale font size precisely so the rendered "2" glyph spans ~750px vertically
    probe = load_font(600)
    pbb = probe.getbbox("2")
    font_size = int(600 * (inner_h - 14) / max(1, (pbb[3] - pbb[1])))
    font = load_font(font_size)
    bb = font.getbbox("2")
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    tx = (W - tw) // 2 - bb[0]
    ty = (H - th) // 2 - bb[1]

    # Soft pink outer ghostly aura (subtle, ~30% opacity)
    aura = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ad = ImageDraw.Draw(aura)
    ad.text(
        (tx, ty),
        "2",
        font=font,
        fill=(255, 78, 168, 76),
        stroke_width=18,
        stroke_fill=(255, 62, 148, 64),
    )
    aura = aura.filter(ImageFilter.GaussianBlur(20))
    bg = Image.alpha_composite(bg, aura)

    # Exact 50% transparent (alpha = 128) pink-rose "2" body
    ghost = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gd = ImageDraw.Draw(ghost)
    gd.text(
        (tx, ty),
        "2",
        font=font,
        fill=(255, 118, 186, 128),
        stroke_width=10,
        stroke_fill=(255, 210, 236, 128),
    )
    bg = Image.alpha_composite(bg, ghost)

    # 3. Mask into macOS rounded squircle with outer shadow + rose-pink/amber bezel
    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))

    shadow_mask = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(shadow_mask).rounded_rectangle(
        [x0, y0 + 18, x1, y1 + 18], radius=rad, fill=(0, 0, 0, 130)
    )
    shadow_mask = shadow_mask.filter(ImageFilter.GaussianBlur(24))
    canvas.alpha_composite(shadow_mask)

    mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(mask).rounded_rectangle([x0, y0, x1, y1], radius=rad, fill=255)
    body = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    body.paste(bg, (0, 0), mask)

    bd = ImageDraw.Draw(body)
    bd.rounded_rectangle([x0, y0, x1, y1], radius=rad, outline=(222, 82, 136, 255), width=26)
    bd.rounded_rectangle([x0, y0, x1, y1], radius=rad, outline=ghr.INK, width=8)
    bd.rounded_rectangle([x0 + 24, y0 + 24, x1 - 24, y1 - 24], radius=rad - 20, outline=ghr.INK, width=6)
    canvas.alpha_composite(body)

    # 4. Render native 512x512 3D Blinn-Phong Repton facing the OPPOSITE direction (look_r)
    old_res = g3d.RES
    g3d.RES = 512
    repton_hi = g3d.render_repton("look_r")
    g3d.RES = old_res
    repton_scaled = repton_hi.resize((690, 690), Image.Resampling.LANCZOS)

    rx = (W - repton_scaled.width) // 2 - 6
    ry = (H - repton_scaled.height) // 2 + 12
    rep_shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    alpha_ch = repton_scaled.split()[3]
    dark_sil = Image.new("RGBA", repton_scaled.size, (14, 8, 16, 175))
    rep_shadow.paste(dark_sil, (rx - 16, ry + 24), alpha_ch)
    rep_shadow = rep_shadow.filter(ImageFilter.GaussianBlur(18))
    clipped_shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    clipped_shadow.paste(rep_shadow, (0, 0), mask)
    canvas.alpha_composite(clipped_shadow)

    canvas.alpha_composite(repton_scaled, (rx, ry))

    os.makedirs(os.path.dirname(OUT_PNG), exist_ok=True)
    canvas.save(OUT_PNG)
    canvas.resize((256, 256), Image.Resampling.LANCZOS).save(OUT_256)
    print(f"Generated {OUT_PNG} ({W}x{H}) and {OUT_256} (256x256)")


if __name__ == "__main__":
    main()
