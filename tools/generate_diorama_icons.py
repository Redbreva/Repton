#!/usr/bin/env python3
"""Generates full-bleed 1024x1024 miniature-diorama hero artwork for Repton.app
and Repton Two.app (zero border rings, zero text/numbers), then reframes each
onto the standard macOS squircle via `BBCGameKit/Tools/reframe_icon.swift` and
builds `assets/AppIcon.icns` and `assets/AppIcon2.icns`.
"""
from __future__ import annotations

import shutil
import subprocess
import tempfile
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SPRITES = ROOT / "assets" / "sprites"
PIXAR = SPRITES / "pixar"
REFRAME = Path.home() / "Developer" / "BBCGameKit" / "Tools" / "reframe_icon.swift"
SIZE = 1024


def load_sprite(name: str) -> Image.Image:
    large = ROOT / "Blender" / "icon" / name      # the characters, at the size Blender renders them
    if large.exists():
        return Image.open(large).convert("RGBA")
    pixar_path = PIXAR / name
    if pixar_path.exists():
        return Image.open(pixar_path).convert("RGBA")
    return Image.open(SPRITES / name).convert("RGBA")


def tile_full(tile: Image.Image, tile_px: int = 256) -> Image.Image:
    t = tile.convert("RGBA").resize((tile_px, tile_px), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 255))
    for y in range(0, SIZE, tile_px):
        for x in range(0, SIZE, tile_px):
            canvas.paste(t, (x, y))
    return canvas


def radial_glow(cx: int, cy: int, radius: int, color: tuple[int, int, int, int]) -> Image.Image:
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    d = np.sqrt((xx - cx) ** 2 + (yy - cy) ** 2) / float(radius)
    fall = np.clip(1.0 - d, 0.0, 1.0) ** 2.2
    rgba = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
    rgba[:, :, 0] = color[0]
    rgba[:, :, 1] = color[1]
    rgba[:, :, 2] = color[2]
    rgba[:, :, 3] = (fall * color[3]).astype(np.uint8)
    return Image.fromarray(rgba, "RGBA")


def paste_with_shadow(base: Image.Image, spr: Image.Image, cx: int, cy: int, height: int, shadow_offset=(0, 20), blur=22, alpha=160) -> None:
    aspect = spr.width / max(1, spr.height)
    dw = int(round(height * aspect))
    resized = spr.resize((dw, height), Image.Resampling.LANCZOS)
    x = cx - dw // 2
    y = cy - height // 2

    sh = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    sh_alpha = resized.getchannel("A").point(lambda a: int(a * (alpha / 255.0)))
    black = Image.new("RGBA", (dw, height), (0, 0, 0, 255))
    black.putalpha(sh_alpha)
    sh.paste(black, (x + shadow_offset[0], y + shadow_offset[1]), black)
    base.alpha_composite(sh.filter(ImageFilter.GaussianBlur(blur)))
    base.alpha_composite(resized, (x, y))


def vignette(base: Image.Image, strength: float = 0.55) -> Image.Image:
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    nx = (xx - SIZE * 0.5) / (SIZE * 0.5)
    ny = (yy - SIZE * 0.5) / (SIZE * 0.5)
    r = np.sqrt(nx * nx + ny * ny)
    v = np.clip((r - 0.55) / 0.85, 0.0, 1.0) ** 1.6 * strength
    arr = np.array(base, dtype=np.float32)
    arr[:, :, :3] *= (1.0 - v[:, :, None])
    return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), "RGBA")


def build_icns(png_path: Path, icns_path: Path) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / "AppIcon.iconset"
        iconset.mkdir()
        for sz in (16, 32, 128, 256, 512):
            subprocess.run(["sips", "-s", "format", "png", "-z", str(sz), str(sz), str(png_path),
                            "--out", str(iconset / f"icon_{sz}x{sz}.png")], check=True, stdout=subprocess.DEVNULL)
            sz2 = sz * 2
            subprocess.run(["sips", "-s", "format", "png", "-z", str(sz2), str(sz2), str(png_path),
                            "--out", str(iconset / f"icon_{sz}x{sz}@2x.png")], check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(icns_path)], check=True)


def make_repton_icon() -> None:
    brick = load_sprite("wall_brick_center.png")
    repton = load_sprite("repton_stand_look_right.png")
    diamond = load_sprite("diamond.png")

    bg = tile_full(brick, 256)
    # Recessed warm dark cavern arch center
    arch_mask = Image.new("L", (SIZE, SIZE), 0)
    ad = ImageDraw.Draw(arch_mask)
    ad.rounded_rectangle([140, 120, SIZE - 140, SIZE + 80], radius=340, fill=255)
    cavern = Image.new("RGBA", (SIZE, SIZE), (14, 22, 40, 232))
    cavern.putalpha(arch_mask.point(lambda v: int(v * 0.90)).filter(ImageFilter.GaussianBlur(8)))
    bg.alpha_composite(cavern)
    bg.alpha_composite(radial_glow(512, 460, 460, (72, 188, 255, 130)))
    bg.alpha_composite(radial_glow(512, 340, 320, (255, 214, 122, 95)))
    bg = vignette(bg, 0.42)

    paste_with_shadow(bg, diamond, cx=745, cy=330, height=250, shadow_offset=(0, 14), blur=16, alpha=145)
    paste_with_shadow(bg, repton, cx=470, cy=535, height=800, shadow_offset=(0, 22), blur=24, alpha=180)

    raw_path = Path("/tmp/repton_raw_icon.png")
    out_png = ROOT / "assets" / "AppIcon.png"
    out_icns = ROOT / "assets" / "AppIcon.icns"
    bg.save(raw_path, "PNG")
    subprocess.run(["swift", str(REFRAME), str(raw_path), str(out_png), "0"], check=True)
    build_icns(out_png, out_icns)
    print(f"Wrote {out_png} and {out_icns}")


def make_repton2_icon() -> None:
    gold_brick = load_sprite("wall_yellow_bricks.png")
    repton = load_sprite("repton_stand_look_left.png")
    spirit = load_sprite("r3_spirit_1.png")
    transporter = load_sprite("r3_transporter.png")

    bg = tile_full(gold_brick, 256)
    # Recessed twilight emerald-indigo portal cavern
    portal_mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(portal_mask).rounded_rectangle([140, 120, SIZE - 140, SIZE + 80], radius=340, fill=255)
    cavern = Image.new("RGBA", (SIZE, SIZE), (14, 24, 42, 232))
    cavern.putalpha(portal_mask.point(lambda v: int(v * 0.90)).filter(ImageFilter.GaussianBlur(8)))
    bg.alpha_composite(cavern)
    bg.alpha_composite(radial_glow(512, 460, 480, (164, 86, 255, 130)))
    bg.alpha_composite(radial_glow(320, 310, 300, (56, 232, 255, 145)))
    bg = vignette(bg, 0.42)

    paste_with_shadow(bg, transporter, cx=512, cy=480, height=560, shadow_offset=(0, 0), blur=26, alpha=90)
    paste_with_shadow(bg, spirit, cx=262, cy=335, height=230, shadow_offset=(0, 12), blur=18, alpha=130)
    paste_with_shadow(bg, repton, cx=545, cy=535, height=800, shadow_offset=(0, 22), blur=24, alpha=180)

    raw_path = Path("/tmp/repton2_raw_icon.png")
    out_png = ROOT / "assets" / "AppIcon2.png"
    out_icns = ROOT / "assets" / "AppIcon2.icns"
    bg.save(raw_path, "PNG")
    subprocess.run(["swift", str(REFRAME), str(raw_path), str(out_png), "0"], check=True)
    build_icns(out_png, out_icns)
    print(f"Wrote {out_png} and {out_icns}")


def main() -> None:
    if not REFRAME.exists():
        raise FileNotFoundError(f"Missing {REFRAME}")
    make_repton_icon()
    make_repton2_icon()


if __name__ == "__main__":
    main()
