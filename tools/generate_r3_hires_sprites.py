#!/usr/bin/env python3
"""
Generate 128x128 Hi-Res RGBA sprites for all new BBC Repton 3 objects,
styled to match the existing Hi-Res 3D/painted sprite set in assets/sprites/.
"""

import math
import os
from PIL import Image, ImageDraw, ImageFilter

OUT_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "assets",
    "sprites",
)
S = 128


def save_sprite(img: Image.Image, name: str) -> None:
    os.makedirs(OUT_DIR, exist_ok=True)
    path = os.path.join(OUT_DIR, name)
    img.save(path, "PNG")
    print(f"Generated {path}")


def make_spirit(phase: int) -> Image.Image:
    """Glowing spectral cyan/white wisp spirit (two animation frames)."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    px = img.load()
    cx, cy = 64.0, 62.0
    rot = 0.0 if phase == 0 else math.pi / 4.0
    for y in range(S):
        for x in range(S):
            dx = (x - cx) / 52.0
            dy = (y - cy) / 52.0
            r = math.hypot(dx, dy)
            ang = math.atan2(dy, dx) + rot
            # 4-lobed spectral swirl
            wobble = 0.14 * math.sin(4.0 * ang + r * 4.5) + 0.06 * math.cos(8.0 * ang)
            d = r - wobble
            if d < 1.0:
                t = max(0.0, 1.0 - d)
                core = max(0.0, 1.0 - r * 1.9)
                glow = t ** 1.6
                red = int(min(255, 70 * glow + 210 * core))
                grn = int(min(255, 225 * glow + 245 * core))
                blu = int(min(255, 255 * glow + 255 * core))
                alp = int(min(255, 255 * (t ** 1.15)))
                px[x, y] = (red, grn, blu, alp)
    # Eyes for character
    d = ImageDraw.Draw(img)
    eye_y = 54 if phase == 0 else 56
    d.ellipse((46, eye_y - 6, 58, eye_y + 7), fill=(15, 35, 75, 240))
    d.ellipse((70, eye_y - 6, 82, eye_y + 7), fill=(15, 35, 75, 240))
    d.ellipse((49, eye_y - 4, 54, eye_y + 1), fill=(255, 255, 255, 255))
    d.ellipse((73, eye_y - 4, 78, eye_y + 1), fill=(255, 255, 255, 255))
    return img


def make_cage() -> Image.Image:
    """Metallic barred spirit cage with golden frame and steel vertical bars."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Dark interior backing
    d.rounded_rectangle((10, 10, 118, 118), radius=10, fill=(20, 26, 36, 225))
    # Subtle inner cyan spirit-trap shimmer
    for i in range(18, 110, 4):
        d.line((i, 16, i, 112), fill=(35, 70, 95, 65), width=1)
    # Vertical steel bars with specular highlight
    for bx in (26, 45, 64, 83, 102):
        d.rectangle((bx - 4, 14, bx + 4, 114), fill=(95, 105, 120, 255))
        d.rectangle((bx - 2, 14, bx + 1, 114), fill=(195, 208, 225, 255))
        d.rectangle((bx + 2, 14, bx + 4, 114), fill=(52, 58, 68, 255))
    # Horizontal crossbars
    for by in (44, 84):
        d.rectangle((14, by - 3, 114, by + 3), fill=(120, 130, 145, 255))
        d.rectangle((14, by - 2, 114, by), fill=(205, 215, 230, 255))
    # Outer golden-bronze frame
    d.rounded_rectangle((8, 8, 120, 120), radius=10, outline=(215, 170, 62, 255), width=9)
    d.rounded_rectangle((11, 11, 117, 117), radius=8, outline=(250, 224, 130, 255), width=2)
    d.rounded_rectangle((6, 6, 122, 122), radius=12, outline=(95, 68, 22, 255), width=2)
    # Corner rivets
    for rx, ry in ((16, 16), (112, 16), (16, 112), (112, 112)):
        d.ellipse((rx - 4, ry - 4, rx + 4, ry + 4), fill=(255, 235, 155, 255), outline=(90, 60, 18, 255))
    return img


def make_fungus() -> Image.Image:
    """Vivid toxic green bubbling organic fungus cluster."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    blobs = [
        (64, 66, 46, (28, 120, 38, 255)),
        (36, 48, 28, (36, 148, 44, 255)),
        (92, 50, 27, (32, 140, 42, 255)),
        (42, 88, 26, (30, 132, 38, 255)),
        (88, 86, 28, (38, 152, 46, 255)),
        (64, 34, 24, (45, 168, 52, 255)),
        (64, 96, 24, (26, 115, 36, 255)),
        (26, 68, 20, (34, 145, 42, 255)),
        (102, 68, 20, (34, 145, 42, 255)),
    ]
    for bx, by, br, col in blobs:
        d.ellipse((bx - br, by - br, bx + br, by + br), fill=col, outline=(14, 65, 20, 255), width=2)
    # Bright lime spore pustules & specular highlights
    spores = [
        (42, 42, 11), (86, 44, 10), (64, 62, 14),
        (40, 82, 10), (88, 84, 11), (64, 32, 8), (64, 94, 8),
        (28, 64, 7), (98, 64, 7),
    ]
    for sx, sy, sr in spores:
        d.ellipse((sx - sr, sy - sr, sx + sr, sy + sr), fill=(115, 232, 68, 255))
        d.ellipse(
            (sx - sr + 2, sy - sr + 2, sx + sr // 2, sy + sr // 2),
            fill=(205, 255, 130, 255),
        )
    return img


def make_transporter() -> Image.Image:
    """Futuristic glowing magenta/cyan concentric teleport pad."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Metallic octagonal housing
    d.rounded_rectangle((8, 8, 120, 120), radius=18, fill=(42, 46, 64, 255), outline=(145, 155, 180, 255), width=4)
    d.rounded_rectangle((16, 16, 112, 112), radius=14, fill=(18, 20, 36, 255), outline=(80, 90, 120, 255), width=2)
    # Glowing concentric portal rings
    rings = [
        (44, (190, 45, 225, 255), 5),
        (34, (65, 215, 255, 255), 4),
        (24, (235, 95, 255, 255), 4),
        (14, (140, 245, 255, 255), 3),
    ]
    for r, col, w in rings:
        d.ellipse((64 - r, 64 - r, 64 + r, 64 + r), outline=col, width=w)
    # Bright vortex center
    d.ellipse((55, 55, 73, 73), fill=(255, 235, 255, 255))
    # Corner emitter nodes
    for ex, ey in ((20, 20), (108, 20), (20, 108), (108, 108)):
        d.ellipse((ex - 6, ey - 6, ex + 6, ey + 6), fill=(70, 225, 255, 255), outline=(255, 255, 255, 255), width=2)
    return img


def make_skull() -> Image.Image:
    """Menacing shaded bone skull hazard."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Subtle red danger glow behind skull
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((14, 12, 114, 116), fill=(190, 28, 32, 95))
    glow = glow.filter(ImageFilter.GaussianBlur(8))
    img.alpha_composite(glow)
    d = ImageDraw.Draw(img)

    # Cranium
    d.ellipse((20, 14, 108, 86), fill=(232, 226, 210, 255), outline=(92, 84, 72, 255), width=3)
    # Jaw
    d.rounded_rectangle((36, 70, 92, 114), radius=14, fill=(218, 210, 194, 255), outline=(92, 84, 72, 255), width=3)
    # Blend cranium-jaw seam
    d.ellipse((24, 18, 104, 82), fill=(238, 233, 218, 255))
    # Specular forehead highlight
    d.ellipse((34, 22, 76, 44), fill=(255, 252, 245, 220))
    # Dark eye sockets with sinister red pinpoint
    d.ellipse((32, 46, 56, 70), fill=(24, 18, 22, 255))
    d.ellipse((72, 46, 96, 70), fill=(24, 18, 22, 255))
    d.ellipse((41, 55, 47, 61), fill=(235, 55, 45, 255))
    d.ellipse((81, 55, 87, 61), fill=(235, 55, 45, 255))
    # Nasal cavity
    d.polygon([(64, 68), (57, 82), (71, 82)], fill=(30, 24, 26, 255))
    # Teeth dividers
    for tx in (46, 55, 64, 73, 82):
        d.line((tx, 92, tx, 112), fill=(72, 66, 58, 255), width=3)
    d.line((40, 92, 88, 92), fill=(72, 66, 58, 255), width=2)
    return img


def make_timebomb() -> Image.Image:
    """Classic metallic bomb with glowing red timer light & sparkling fuse."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    px = img.load()
    cx, cy, rad = 62.0, 74.0, 42.0
    for y in range(S):
        for x in range(S):
            dx = (x - cx) / rad
            dy = (y - cy) / rad
            r2 = dx * dx + dy * dy
            if r2 <= 1.0:
                nz = math.sqrt(max(0.0, 1.0 - r2))
                # Directional light from top-left
                lit = max(0.0, (-0.55 * dx - 0.65 * dy + 0.55 * nz))
                spec = max(0.0, (-0.45 * dx - 0.55 * dy + 0.7 * nz)) ** 10
                base = 34 + 95 * lit + 125 * spec
                r = int(min(255, base * 0.95))
                g = int(min(255, base * 0.98))
                b = int(min(255, base * 1.12))
                px[x, y] = (r, g, b, 255)
    d = ImageDraw.Draw(img)
    # Fuse collar
    d.rounded_rectangle((50, 26, 74, 38), radius=4, fill=(135, 142, 155, 255), outline=(45, 48, 56, 255), width=2)
    # Curved fuse cord
    d.arc((60, 8, 102, 46), start=190, end=330, fill=(210, 175, 115, 255), width=5)
    # Bright orange-yellow spark at fuse tip
    sx, sy = 96, 18
    d.ellipse((sx - 12, sy - 12, sx + 12, sy + 12), fill=(255, 110, 20, 160))
    d.ellipse((sx - 7, sy - 7, sx + 7, sy + 7), fill=(255, 225, 65, 255))
    d.ellipse((sx - 3, sy - 3, sx + 3, sy + 3), fill=(255, 255, 255, 255))
    # Glowing red danger core on bomb face
    d.ellipse((46, 62, 78, 94), fill=(185, 20, 25, 255), outline=(255, 180, 90, 255), width=3)
    d.ellipse((54, 70, 70, 86), fill=(255, 70, 55, 255))
    d.ellipse((57, 73, 63, 79), fill=(255, 215, 190, 255))
    return img


def make_crown() -> Image.Image:
    """Gleaming golden royal crown studded with ruby & sapphire jewels."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Crown body polygon
    pts = [
        (16, 98),
        (12, 40),
        (38, 66),
        (64, 24),
        (90, 66),
        (116, 40),
        (112, 98),
    ]
    d.polygon(pts, fill=(235, 182, 34, 255), outline=(128, 86, 12, 255))
    # Highlight inner polygon
    pts_hi = [
        (22, 92),
        (20, 50),
        (40, 72),
        (64, 34),
        (88, 72),
        (108, 50),
        (106, 92),
    ]
    d.polygon(pts_hi, fill=(255, 218, 78, 255))
    # Base band
    d.rounded_rectangle((14, 88, 114, 108), radius=6, fill=(224, 168, 26, 255), outline=(118, 78, 10, 255), width=3)
    d.rectangle((20, 92, 108, 97), fill=(255, 236, 130, 255))
    # Tip pearls
    for tx, ty in ((14, 38), (64, 22), (114, 38)):
        d.ellipse((tx - 7, ty - 7, tx + 7, ty + 7), fill=(255, 240, 150, 255), outline=(130, 88, 14, 255), width=2)
    # Jewels (ruby center, sapphires flanking)
    d.ellipse((56, 70, 72, 86), fill=(225, 28, 48, 255), outline=(255, 220, 140, 255), width=2)
    d.ellipse((59, 73, 64, 78), fill=(255, 170, 180, 255))
    for jx in (32, 96):
        d.ellipse((jx - 6, 92, jx + 6, 104), fill=(35, 125, 245, 255), outline=(255, 228, 140, 255), width=2)
    d.ellipse((58, 92, 70, 104), fill=(225, 30, 50, 255), outline=(255, 228, 140, 255), width=2)
    return img


def make_time_capsule() -> Image.Image:
    """Brass & glowing cyan hourglass time capsule."""
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Brass top & bottom caps
    d.rounded_rectangle((24, 10, 104, 26), radius=6, fill=(218, 170, 52, 255), outline=(102, 72, 16, 255), width=3)
    d.rounded_rectangle((24, 102, 104, 118), radius=6, fill=(218, 170, 52, 255), outline=(102, 72, 16, 255), width=3)
    # Side pillars
    for px0 in (30, 92):
        d.rectangle((px0, 24, px0 + 6, 104), fill=(195, 148, 42, 255))
    # Glass bulbs
    d.polygon([(38, 26), (90, 26), (70, 64), (58, 64)], fill=(70, 210, 245, 190), outline=(185, 248, 255, 255))
    d.polygon([(58, 64), (70, 64), (90, 102), (38, 102)], fill=(70, 210, 245, 190), outline=(185, 248, 255, 255))
    # Golden sand inside
    d.polygon([(46, 38), (82, 38), (67, 60), (61, 60)], fill=(255, 215, 72, 245))
    d.polygon([(62, 64), (66, 64), (65, 86), (63, 86)], fill=(255, 225, 95, 245))
    d.polygon([(46, 100), (82, 100), (64, 78)], fill=(255, 215, 72, 245))
    # Specular glass highlight
    d.line((44, 30, 57, 56), fill=(255, 255, 255, 215), width=3)
    d.line((44, 96, 57, 72), fill=(255, 255, 255, 185), width=3)
    return img


def make_wall_mirror() -> Image.Image:
    """Reflective beveled crystal/mirror masonry tile."""
    img = Image.new("RGBA", (S, S), (120, 142, 165, 255))
    d = ImageDraw.Draw(img)
    # Beveled metallic border
    d.polygon([(0, 0), (S, 0), (S - 12, 12), (12, 12)], fill=(225, 238, 250, 255))
    d.polygon([(0, 0), (12, 12), (12, S - 12), (0, S)], fill=(195, 212, 230, 255))
    d.polygon([(0, S), (12, S - 12), (S - 12, S - 12), (S, S)], fill=(58, 72, 92, 255))
    d.polygon([(S, 0), (S, S), (S - 12, S - 12), (S - 12, 12)], fill=(78, 94, 118, 255))
    # Mirror face
    d.rectangle((12, 12, S - 12, S - 12), fill=(112, 146, 178, 255))
    # Diagonal specular streaks
    d.polygon([(16, 48), (48, 16), (72, 16), (16, 72)], fill=(215, 238, 255, 195))
    d.polygon([(52, 112), (112, 52), (112, 74), (74, 112)], fill=(185, 218, 245, 145))
    d.rectangle((12, 12, S - 12, S - 12), outline=(45, 58, 76, 255), width=2)
    return img


def main() -> None:
    save_sprite(make_spirit(0), "r3_spirit_1.png")
    save_sprite(make_spirit(1), "r3_spirit_2.png")
    save_sprite(make_cage(), "r3_cage.png")
    save_sprite(make_fungus(), "r3_fungus.png")
    save_sprite(make_transporter(), "r3_transporter.png")
    save_sprite(make_skull(), "r3_skull.png")
    save_sprite(make_timebomb(), "r3_timebomb.png")
    save_sprite(make_crown(), "r3_crown.png")
    save_sprite(make_time_capsule(), "r3_time_capsule.png")
    save_sprite(make_wall_mirror(), "r3_wall_mirror.png")


if __name__ == "__main__":
    main()
