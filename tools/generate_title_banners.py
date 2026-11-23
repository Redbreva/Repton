#!/usr/bin/env python3
"""
Generate matching high-resolution (1536x384 -> 768x192, 4:1) title banners for both apps,
sharing the exact same iconic Superior Software notched white plaque style:
  - assets/screens/repton_logo.png   : REPTON+ (white notched plaque, royal-blue-to-white chrome)
  - assets/screens/repton2_logo.png  : REPTON 2 (matching white notched plaque, pink-to-crimson chrome)
"""

import os
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "assets",
    "screens",
)
W, H = 1536, 384


def load_font(size: int) -> ImageFont.FreeTypeFont:
    for path in (
        "/System/Library/Fonts/Supplemental/Arial Black.ttf",
        "/System/Library/Fonts/Supplemental/Impact.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/System/Library/Fonts/Avenir Next.ttc",
    ):
        if os.path.exists(path):
            try:
                return ImageFont.truetype(path, size)
            except Exception:
                pass
    return ImageFont.load_default()


def vertical_gradient(w: int, h: int, stops: list[tuple[float, tuple[int, int, int]]]) -> Image.Image:
    img = Image.new("RGB", (w, h))
    px = img.load()
    for y in range(h):
        t = y / max(1, h - 1)
        col = stops[-1][1]
        for i in range(len(stops) - 1):
            t0, s0 = stops[i]
            t1, s1 = stops[i + 1]
            if t0 <= t <= t1:
                u = (t - t0) / max(1e-6, t1 - t0)
                col = (
                    int(s0[0] * (1 - u) + s1[0] * u),
                    int(s0[1] * (1 - u) + s1[1] * u),
                    int(s0[2] * (1 - u) + s1[2] * u),
                )
                break
        for x in range(w):
            px[x, y] = col
    return img


def make_plaque_banner(
    text: str,
    frame_rgb: tuple[int, int, int],
    letter_grad: list[tuple[float, tuple[int, int, int]]],
    font_size: int = 200,
    letter_spacing: int = 12,
) -> Image.Image:
    """Create a transparent-backed notched plaque matching the original Hi-Res Repton header."""
    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))

    # Outer notched red/crimson brick frame
    ox0, oy0, ox1, oy1 = 56, 20, W - 56, H - 20
    outer_mask = Image.new("L", (W, H), 0)
    om = ImageDraw.Draw(outer_mask)
    om.rounded_rectangle((ox0, oy0, ox1, oy1), radius=18, fill=255)
    # 3 crisp brick notches on left and right edges (matching original Hi-Res plaque!)
    notch_w, notch_h = 34, 48
    for ny in (74, 168, 262):
        om.rectangle((ox0, ny, ox0 + notch_w, ny + notch_h), fill=0)
        om.rectangle((ox1 - notch_w, ny, ox1, ny + notch_h), fill=0)

    # Thick black outline around the notched plaque
    border_mask = outer_mask.filter(ImageFilter.MaxFilter(15))
    border_img = Image.new("RGBA", (W, H), (14, 14, 20, 255))
    border_img.putalpha(border_mask)
    canvas.alpha_composite(border_img)

    # Coloured notched frame fill
    frame_img = Image.new("RGBA", (W, H), (*frame_rgb, 255))
    frame_img.putalpha(outer_mask)
    canvas.alpha_composite(frame_img)

    # Crisp white inner plaque with black inner border
    ix0, iy0, ix1, iy1 = ox0 + 52, oy0 + 26, ox1 - 52, oy1 - 26
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle(
        (ix0 - 6, iy0 - 6, ix1 + 6, iy1 + 6),
        radius=12,
        fill=(14, 14, 20, 255),
    )
    d.rounded_rectangle(
        (ix0, iy0, ix1, iy1),
        radius=8,
        fill=(248, 250, 255, 255),
    )

    # Render centered bold chrome lettering with crisp black outline
    font = load_font(font_size)
    metrics = []
    max_h = 0
    for ch in text:
        if ch == " ":
            metrics.append((44, 0, 0, 0))
        else:
            bb = font.getbbox(ch)
            metrics.append((bb[2] - bb[0], bb[0], bb[1], bb[3]))
            max_h = max(max_h, bb[3] - bb[1])
    total_w = sum(m[0] for m in metrics) + letter_spacing * (len(text) - 1)

    pad = 18
    lw, lh = total_w + pad * 2, max_h + pad * 2
    fill_mask = Image.new("L", (lw, lh), 0)
    fd = ImageDraw.Draw(fill_mask)
    out_mask = Image.new("L", (lw, lh), 0)
    od = ImageDraw.Draw(out_mask)

    cx = pad
    for ch, (cw, bx0, by0, by1) in zip(text, metrics):
        if ch != " ":
            dy = pad + (max_h - (by1 - by0)) // 2 - by0
            fd.text((cx - bx0, dy), ch, font=font, fill=255)
            od.text((cx - bx0, dy), ch, font=font, fill=255, stroke_width=10, stroke_fill=255)
        cx += cw + letter_spacing

    lx0 = (W - total_w) // 2
    ly0 = (H - max_h) // 2

    out_layer = Image.new("RGBA", (lw, lh), (12, 16, 28, 255))
    out_layer.putalpha(out_mask)
    canvas.alpha_composite(out_layer, (lx0 - pad, ly0 - pad))

    grad_img = vertical_gradient(lw, lh, letter_grad).convert("RGBA")
    grad_img.putalpha(fill_mask)
    canvas.alpha_composite(grad_img, (lx0 - pad, ly0 - pad))

    return canvas.resize((768, 192), Image.Resampling.LANCZOS)


def main() -> None:
    os.makedirs(OUT_DIR, exist_ok=True)

    # Repton+ : Classic blue chrome gradient inside red-orange notched white plaque
    blue_chrome = [
        (0.00, (16, 48, 148)),
        (0.30, (48, 108, 224)),
        (0.48, (220, 238, 255)),
        (0.54, (28, 66, 165)),
        (0.78, (118, 178, 245)),
        (1.00, (242, 248, 255)),
    ]
    p1 = os.path.join(OUT_DIR, "repton_logo.png")
    make_plaque_banner("REPTON+", (214, 68, 42), blue_chrome, font_size=196).save(p1, "PNG")
    print("Generated", p1)

    # Repton 2 : Matching white notched plaque in pink/rose-to-crimson chrome shades + "2"
    pink_chrome = [
        (0.00, (175, 22, 68)),
        (0.28, (238, 86, 138)),
        (0.48, (255, 232, 242)),
        (0.54, (195, 32, 82)),
        (0.78, (248, 138, 178)),
        (1.00, (255, 242, 248)),
    ]
    p2 = os.path.join(OUT_DIR, "repton2_logo.png")
    make_plaque_banner("REPTON 2", (206, 56, 104), pink_chrome, font_size=192).save(p2, "PNG")
    print("Generated", p2)


if __name__ == "__main__":
    main()
