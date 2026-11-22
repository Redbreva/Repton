#!/usr/bin/env python3
"""Generate a 1024x1024 macOS App & Dock icon for BBC Repton.

Uses the Hi-Res terracotta brick wall block as the background inside a macOS
squircle bezel with warm amber-orange trim, and a crisp native 512x512 3D
Blinn-Phong render of Repton looking left in the foreground with soft drop shadow.
"""

import os
import sys
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "tools"))

import generate_3d_sprites as g3d
import generate_hires_sprites as ghr

OUT_PNG = os.path.join(ROOT, "assets", "AppIcon.png")


def main():
    W = H = 1024
    # Standard macOS icon squircle inset (824x824 centered inside 1024x1024)
    pad = 100
    x0, y0, x1, y1 = pad, pad, W - pad, H - pad
    rad = 185

    # 1. Build crisp 1024x1024 tiled Hi-Res brick wall background (2x2 of 512px bricks)
    bg = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    wall_tile = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
    ghr.draw_brick_pattern(ImageDraw.Draw(wall_tile), 0, 0, 512, 512)
    for ty in (0, 512):
        for tx in (0, 512):
            bg.paste(wall_tile, (tx, ty))

    # Subtle radial vignette so the 3D Repton hero pops off the brick wall
    vig = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    vd = ImageDraw.Draw(vig)
    for r in range(520, 120, -8):
        alpha = int(max(0, min(110, (r - 120) * 110 / 400)))
        vd.ellipse([W // 2 - r, H // 2 - r, W // 2 + r, H // 2 + r], outline=(14, 10, 18, alpha), width=10)
    bg = Image.alpha_composite(bg, vig)

    # 2. Mask into macOS rounded squircle with outer shadow + warm amber-orange bezel
    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))

    # Soft macOS icon drop shadow
    shadow_mask = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(shadow_mask).rounded_rectangle(
        [x0, y0 + 18, x1, y1 + 18], radius=rad, fill=(0, 0, 0, 130)
    )
    shadow_mask = shadow_mask.filter(ImageFilter.GaussianBlur(24))
    canvas.alpha_composite(shadow_mask)

    # Rounded icon body
    mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(mask).rounded_rectangle([x0, y0, x1, y1], radius=rad, fill=255)
    body = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    body.paste(bg, (0, 0), mask)

    # Warm amber-orange bevel border + crisp dark ink edge (matching Hi-Res walls!)
    bd = ImageDraw.Draw(body)
    bd.rounded_rectangle([x0, y0, x1, y1], radius=rad, outline=ghr.YELLOW_TRIM, width=26)
    bd.rounded_rectangle([x0, y0, x1, y1], radius=rad, outline=ghr.INK, width=8)
    bd.rounded_rectangle([x0 + 24, y0 + 24, x1 - 24, y1 - 24], radius=rad - 20, outline=ghr.INK, width=6)
    canvas.alpha_composite(body)

    # 3. Render native 512x512 3D Blinn-Phong Repton looking left (zero upscaling blur!)
    old_res = g3d.RES
    g3d.RES = 512
    repton_hi = g3d.render_repton("look_l")
    g3d.RES = old_res
    repton_scaled = repton_hi.resize((690, 690), Image.Resampling.LANCZOS)

    # Soft cast drop shadow behind Repton onto the brick wall
    rx = (W - repton_scaled.width) // 2 + 6
    ry = (H - repton_scaled.height) // 2 + 12
    rep_shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    alpha_ch = repton_scaled.split()[3]
    dark_sil = Image.new("RGBA", repton_scaled.size, (10, 8, 14, 175))
    rep_shadow.paste(dark_sil, (rx + 18, ry + 24), alpha_ch)
    rep_shadow = rep_shadow.filter(ImageFilter.GaussianBlur(18))
    # Clip shadow inside icon squircle
    clipped_shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    clipped_shadow.paste(rep_shadow, (0, 0), mask)
    canvas.alpha_composite(clipped_shadow)

    # Composite Repton looking left cleanly on top
    canvas.alpha_composite(repton_scaled, (rx, ry))

    os.makedirs(os.path.dirname(OUT_PNG), exist_ok=True)
    canvas.save(OUT_PNG)
    print(f"Generated {OUT_PNG} ({W}x{H})")


if __name__ == "__main__":
    main()
