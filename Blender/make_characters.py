"""Builds every pose and renders the game's pictures.
On screen: run in Repton_characters.blend. Headless, from the repository's folder:
  Blender --background Blender/Repton_characters.blend --python Blender/make_characters.py -- <out folder> [blue]
"""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))) if "__file__" in globals() else None
from character_kit import *
import repton, monster, poses


def make(out, names=None, shirt="yellow", spacing=2.4):
    os.makedirs(out, exist_ok=True)
    clear(); studio()
    x = 0.0
    for n, p in list(poses.REPTON.items()) + list(poses.MONSTER.items()):
        if names and n not in names: continue
        h = monster.build(p, n, x) if n in poses.MONSTER else repton.build(p, n, x, shirt)
        x += spacing
        shoot(h, os.path.join(out, n + ".png"))


if __name__ == "__main__" and "--" in sys.argv:
    a = sys.argv[sys.argv.index("--") + 1:]
    make(a[0], shirt=a[1] if len(a) > 1 else "yellow")
