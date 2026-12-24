"""Repton, after Superior Software's 1985 flyer: egg-shaped head, big eyes, yellow T-shirt, blue trousers."""
from character_kit import *

GREEN = v(0.085, 0.40, 0.055); PALE = v(0.36, 0.62, 0.12); MOUTH = v(0.16, 0.012, 0.015); TONGUE = v(0.75, 0.14, 0.13)
SHIRTS = {"yellow": v(0.93, 0.55, 0.03), "blue": v(0.03, 0.12, 0.72)}
TROUSERS = v(0.035, 0.14, 0.50); BELT = v(0.16, 0.06, 0.02); BOOT = v(0.52, 0.045, 0.02); SOLE = v(0.80, 0.74, 0.60)

STAND = dict(
    yaw=0, lean=0, tilt=0, head=(0, 2, 0), look=(0.0, 0.0),
    arms=dict(L=((0.86, -0.06, -0.55), (0.42, -0.30, -0.86)), R=((-0.86, -0.06, -0.55), (-0.42, -0.30, -0.86))),
    legs=dict(L=((0.42, -0.10, -0.90), (0.14, 0.06, -1.0), (22, 0)), R=((-0.42, -0.10, -0.90), (-0.14, 0.06, -1.0), (-22, 0))),
    ground=True)


def build(pose=None, name="Repton", x=0.0, shirt="yellow"):
    p = dict(STAND); p.update(pose or {})
    T = rot(0, p["lean"], p["tilt"])                       # the trunk
    hip = v(0, 0, 0.66)
    def trunk(a): return hip + T @ v(*a)
    HS = 1.14                                              # the head is drawn this much larger
    Hc = trunk((0, -0.045, 0.875)); H = rot(*p["head"])

    legs = {}
    for s, sx in (("L", 1), ("R", -1)):
        th, sh, foot = p["legs"][s]
        a = hip + v(sx * 0.125, 0, -0.03); k = a + unit(th) * 0.235; f = k + unit(sh) * 0.235
        legs[s] = (a, k, f, foot)
    drop = min(l[2][2] for l in legs.values()) - 0.115 if p["ground"] else p.get("drop", 0)
    obs = []

    # ---- skin: head, neck, arms and hands
    S = Space((-1.05, -0.75, 0.25), (1.05, 0.6, 2.2)); P = S.P
    def head_local(Q): return (Q - Hc) @ H / HS
    eyes = [v(0.137, -0.235, 0.135), v(-0.137, -0.235, 0.135)]; ER = 0.125
    def mouth(q):
        x, z = q[..., 0], q[..., 2]
        top = -0.150 + 1.5 * x * x; low = -0.215 + 3.9 * x * x
        return np.maximum(np.maximum(z - top, low - z), q[..., 1] + 0.18)
    def head(q, carved=True):
        d = ell(q, (0, 0.035, 0.05), (0.335, 0.335, 0.285))
        d = smin(d, ell(q, (0, -0.20, -0.105), (0.265, 0.235, 0.165)), 0.13)
        for e in eyes: d = smin(d, sphere(q, e + v(0, 0.03, 0.012), ER * 1.03), 0.05)
        for sx in (1, -1): d = smax(d, -sphere(q, (sx * 0.052, -0.432, -0.055), 0.017), 0.015)
        for sx in (1, -1): d = smin(d, sphere(q, (sx * 0.222, -0.245, -0.105), 0.035), 0.06)    # cheeks
        if carved: d = smax(d, -np.maximum(mouth(q), -(d + 0.075)), 0.012)
        for e in eyes: d = smax(d, -sphere(q, e, ER * 0.985), 0.006)
        for e in eyes:                                                                          # upper lids
            c = q - e; up = unit((0.16 * np.sign(e[0]), 0.42, 1.0))
            lid = np.maximum(np.maximum(length(c) - ER * 1.13, ER * 1.0 - length(c)), 0.080 - c @ up)
            d = smin(d, lid, 0.012)
        return d
    q = head_local(P)
    d = head(q) * HS
    d = smin(d, cone(P, trunk((0, 0, 0.42)), Hc + H @ v(0, 0.05, -0.10), 0.110, 0.120), 0.06)
    sleeves = []
    for s, sx in (("L", 1), ("R", -1)):
        up, fo = map(unit, p["arms"][s])
        a = trunk((sx * 0.225, 0, 0.415)); e = a + up * 0.25; w = e + fo * 0.22
        arm = union(0.05, cone(P, a, e, 0.088, 0.078), cone(P, e, w, 0.079, 0.068))
        side = unit(v(*p.get("palm", {}).get(s, (1, 0, 0))) - fo * float(fo @ v(*p.get("palm", {}).get(s, (1, 0, 0))))) ; hc = w + fo * 0.065
        hand = ell_dir(P, hc, fo, side, (0.092, 0.092, 0.060))
        for i in (-1, 0, 1):
            b = hc + side * 0.055 * i + fo * 0.045
            t = b + unit(fo + side * 0.42 * i) * 0.085
            hand = smin(hand, cone(P, b, t, 0.034, 0.037), 0.022)
        th = hc - side * sx * 0.06
        hand = smin(hand, cone(P, th, th + unit(fo * 0.5 - side * sx) * 0.075, 0.033, 0.036), 0.025)
        d = smin(d, smin(arm, hand, 0.045), 0.03 if s else 0)
        sleeves.append((a, a + up * 0.175, up))
    def skin(Q):
        q = head_local(Q); x, y, z = q[:, 0], q[:, 1], q[:, 2]
        c = np.tile(GREEN, (len(Q), 1))
        inh = step(0.42, 0.36, length(q - v(0, -0.05, 0)) * 0.9)
        c = mix(c, np.tile(PALE, (len(Q), 1)), inh * step(-0.02, -0.16, z) * step(0.16, -0.12, y) * 0.8)
        deep = (mouth(q) < 0.006) & (head(q, False) < -0.016)
        c[deep] = MOUTH
        c[deep & (z < -0.17 + 2.2 * x * x) & (head(q, False) < -0.03)] = TONGUE
        c[(length(q - v(0.052, -0.432, -0.055)) < 0.022) | (length(q - v(-0.052, -0.432, -0.055)) < 0.022)] = GREEN * 0.25
        return c
    obs.append(S.mesh(d, name + "_skin", material("Skin", rough=0.42, bump=0.16, scale=30, kind="scales", sss=0.12, blotch=0.45, coat=0.15), skin))
    gaze = p["look"]
    for i, e in enumerate(eyes):
        look = H @ rot(gaze[0], gaze[1]) @ unit((-0.10 * np.sign(e[0]), -1, -0.04))
        obs.append(eyeball(name + "_eye%d" % i, Hc + H @ e * HS, ER * HS, look, (0.35, 0.16, 0.01)))

    # ---- T-shirt, with ribbed collar and turned sleeves
    S = Space((-0.75, -0.5, 0.45), (0.75, 0.5, 1.6)); P = S.P; t = (P - hip) @ T
    d = union(0.10, ell(t, (0, 0.0, 0.32), (0.255, 0.195, 0.23)), ell(t, (0, -0.03, 0.13), (0.245, 0.215, 0.19)))
    d = smax(d, 0.015 - t[..., 2], 0.02)
    for a, b, up in sleeves:
        sl = cone(P, a, b + up * 0.05, 0.110, 0.112)
        sl = smax(sl, (P - b) @ up, 0.012)
        d = smin(d, sl, 0.05)
    d = smin(d, np.maximum(length(np.stack([length(t[..., :2]) - 0.125, t[..., 2] - 0.485], -1)) - 0.027, -1), 0.012)
    cy = SHIRTS[shirt]
    def cloth(Q):
        t = (Q - hip) @ T
        c = np.tile(cy, (len(Q), 1))
        rib = (np.abs(t[:, 2] - 0.487) < 0.032) & (length(t[:, :2]) < 0.17)
        for a, b, up in sleeves: rib |= ((Q - b) @ up > -0.030) & (length(Q - b) < 0.16)
        c[rib] = cy * v(0.80, 0.62, 0.5) if shirt == "yellow" else cy * 1.9 + 0.02
        return c
    obs.append(S.mesh(d, name + "_shirt", material("Cloth", rough=0.85, bump=0.12, scale=60, kind="noise", sheen=0.25), cloth))

    # ---- trousers and belt
    S = Space((-0.75, -0.7, -0.35), (0.75, 0.7, 0.95)); P = S.P; t = (P - hip) @ T
    d = ell(t, (0, 0, 0.0), (0.235, 0.20, 0.135))
    for a, k, f, foot in legs.values():
        d = smin(d, union(0.05, cone(P, a, k, 0.128, 0.105), cone(P, k, f + v(0, 0, 0.035), 0.105, 0.098)), 0.055)
        d = smin(d, smax(cone(P, k, f, 0.118, 0.118), np.abs((P - f - unit(k - f) * 0.045) @ unit(k - f)) - 0.030, 0.012), 0.006)
    obs.append(S.mesh(d, name + "_trousers", material("Denim", rough=0.8, bump=0.18, scale=90, kind="noise", sheen=0.2), lambda Q: np.tile(TROUSERS, (len(Q), 1))))
    S = Space((-0.36, -0.36, 0.5), (0.36, 0.36, 0.85)); t = (S.P - hip) @ T
    ring = ell(t * v(1, 1, 0) + v(0, 0, 0), (0, -0.01, 0), (0.262, 0.226, 1))
    d = smax(ring, np.abs(t[..., 2] - 0.035) - 0.036, 0.012)
    obs.append(S.mesh(d, name + "_belt", material("Leather", rough=0.45, bump=0.15, scale=40), lambda Q: np.tile(BELT, (len(Q), 1))))
    b = smax(box(t, (0, -0.236, 0.035), (0.072, 0.022, 0.055), 0.014), -box(t, (0, -0.258, 0.035), (0.040, 0.014, 0.026), 0.006), 0.006)
    obs.append(S.mesh(b, name + "_buckle", material("Gold", rough=0.22, colour=(0.95, 0.60, 0.12), metal=1.0)))

    # ---- boots
    S = Space((-0.85, -0.85, -0.35), (0.85, 0.8, 0.85)); P = S.P; d = None; locs = []
    for a, k, f, (fy, fp) in legs.values():
        R = rot(fy, fp); q = (P - f) @ R
        o = union(0.06, ell(q, (0, -0.105, -0.045), (0.105, 0.150, 0.078)), ell(q, (0, 0.02, -0.02), (0.098, 0.105, 0.10)), cone(q, (0, 0.01, 0), (0, 0.01, 0.06), 0.095, 0.100))
        o = smax(o, -0.115 - q[..., 2], 0.010); o = smax(o, q[..., 2] - 0.075, 0.015)
        d = o if d is None else np.minimum(d, o); locs.append((f, R))
    def boots(Q):
        c = np.tile(BOOT, (len(Q), 1))
        near = np.argmin([length(Q - f - R @ v(0, -0.05, -0.04)) for f, R in locs], 0)
        for i, (f, R) in enumerate(locs):
            c[(((Q - f) @ R)[:, 2] < -0.080) & (near == i)] = SOLE
        return c
    obs.append(S.mesh(d, name + "_boots", material("Boot", rough=0.38, bump=0.08, scale=50, coat=0.3), boots))

    h = gather(name, obs, x, p["yaw"])
    h.location.z = -drop
    return h


def ell_dir(P, c, a, s, r):
    """An ellipsoid lying along a, with s across it."""
    n = np.cross(a, s); M = np.stack([a, s, n], 1)
    return ell((P - c) @ M, (0, 0, 0), r)
