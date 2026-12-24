"""Shrinks the rendered pictures to the game's 192 x 192: python3 Blender/to_game.py <rendered folder> <assets/sprites/pixar>"""
import sys, glob, os
from PIL import Image
for f in sorted(glob.glob(sys.argv[1] + "/*.png")):
    im = Image.open(f).convert("RGBa").resize((192, 192), Image.LANCZOS).convert("RGBA")
    im.save(os.path.join(sys.argv[2], os.path.basename(f)), optimize=True)
