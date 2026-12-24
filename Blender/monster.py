"""The monster that hatches from the eggs: the flyer's lizard, with a plated yellow belly, fangs and a tail."""
from character_kit import *
from repton import ell_dir

DARK = v(0.022, 0.17, 0.045); LIGHT = v(0.07, 0.34, 0.05); GOLD = v(0.85, 0.46, 0.05); MOUTH = v(0.17, 0.008, 0.012); TONGUE = v(0.72, 0.09, 0.10)


def build(pose=None, name="Monster", x=0.0):
    up = (pose or {}).get("up")
    s0 = {"R": -1, "L": 1}.get(up, 0)
    T = rot(0, 0, -5 * s0); hip = v(0, 0, 0.40)
    def tr(*a): return hip + T @ v(*a)
    Hc = tr(0, -0.11, 1.145); H = rot(5 * s0, 0, 7 * s0)
    arms = {s: ((sx * 0.80, -0.16, -0.55), (sx * 0.35, -0.50, -0.70)) for s, sx in (("L", 1), ("R", -1))}
    if up: arms[up] = ((s0 * 0.85, -0.12, 0.55), (s0 * 0.20, -0.22, 1.0))
    obs = []; claws = []
    S = Space((-1.05, -0.8, -0.03), (1.05, 0.95, 2.15)); P = S.P
    q0 = lambda Q: (Q - hip) @ T
    hl = lambda Q: (Q - Hc) @ H
    eyes = [v(0.165, -0.235, 0.120), v(-0.165, -0.235, 0.120)]; ER = 0.118

    def bodyshape(t): return union(0.14, ell(t, (0, 0, 0.30), (0.375, 0.315, 0.40)), ell(t, (0, 0.01, 0.72), (0.300, 0.255, 0.270)))
    def belly(t): return np.maximum(length((t - v(0, 0, 0.40)) * v(1 / 0.255, 0, 1 / 0.47)) - 1, (t[..., 1] + 0.08) * 6)
    def mouth(q):
        a, z = q[..., 0], q[..., 2]
        o = 0.030 if up else 0.0
        return np.maximum(np.maximum(z + 0.095 - 0.55 * a * a, (-0.215 - o + 1.75 * a * a) - z), q[..., 1] + 0.10)
    def head(q, carved=True):
        d = ell(q, (0, 0.02, 0.04), (0.355, 0.300, 0.225))
        d = smin(d, ell(q, (0, -0.155, -0.110), (0.335, 0.250, 0.150)), 0.10)
        for e in eyes: d = smin(d, sphere(q, e + v(0, 0.03, 0.01), ER * 1.05), 0.05)
        for sx in (1, -1): d = smax(d, -sphere(q, (sx * 0.055, -0.392, -0.035), 0.021), 0.015)
        if carved: d = smax(d, -np.maximum(mouth(q), -(d + 0.085)), 0.012)
        for e in eyes: d = smax(d, -sphere(q, e, ER * 0.985), 0.006)
        for e in eyes:                                       # a scowl: the lids slope down to the middle
            sx = np.sign(e[0]); c = q - e; n = unit((-0.55 * sx, 0.28, 1.0))
            d = smin(d, np.maximum(np.maximum(length(c) - ER * 1.17, ER - length(c)), 0.030 - c @ n), 0.012)
            d = smin(d, cone(q, e + v(-0.105 * sx, -0.075, 0.050), e + v(0.095 * sx, -0.035, 0.155), 0.034, 0.030), 0.025)
        return d

    t = q0(P); d = bodyshape(t)
    be = belly(t)
    groove = 0.011 * np.abs(np.cos((t[..., 2] + 0.05) * math.pi / 0.125)) ** 0.7
    d = d - np.where(be < 0, groove * step(0, -0.12, be), 0)
    q = hl(P); d = smin(d, head(q), 0.07)
    for s, sx in (("L", 1), ("R", -1)):
        u, fo = map(unit, arms[s]); a = tr(sx * 0.245, 0, 0.735); e = a + u * 0.27; w = e + fo * 0.22
        arm = union(0.05, cone(P, a, e, 0.120, 0.092), cone(P, e, w, 0.095, 0.078))
        base = v(-1, 0, 0) if s == up else v(1, 0, 0)
        side = unit(base - fo * float(fo @ base)); hc = w + fo * 0.06
        hand = ell_dir(P, hc, fo, side, (0.095, 0.105, 0.070))
        for i in (-1, 0, 1):
            b = hc + side * 0.066 * i + fo * 0.045; dr = unit(fo + side * 0.45 * i); tip = b + dr * 0.075
            hand = smin(hand, cone(P, b, tip, 0.042, 0.038), 0.022); claws.append((tip + dr * 0.005, tip + dr * 0.085, 0.030))
        d = smin(d, smin(arm, hand, 0.05), 0.06)
        a = v(sx * 0.195, 0, 0.42); k = v(sx * 0.255, -0.05, 0.20); f = v(sx * 0.265, -0.05, 0.085)
        lg = union(0.06, cone(P, a, k, 0.170, 0.125), cone(P, k, f, 0.120, 0.095), ell(P, (sx * 0.275, -0.12, 0.070), (0.125, 0.175, 0.080)))
        for i in (-1, 0, 1):
            b = v(sx * 0.275 + 0.078 * i, -0.225, 0.052); dr = unit((0.28 * i, -1, -0.02)); tip = b + dr * 0.045
            lg = smin(lg, cone(P, b, tip, 0.045, 0.042), 0.02); claws.append((tip, tip + dr * 0.085 + v(0, 0, -0.015), 0.030))
        d = smin(d, smax(lg, 0.004 - P[..., 2], 0.01), 0.06)
    pts = [v(0, 0.20, 0.42), v(0.22, 0.42, 0.24), v(0.52, 0.45, 0.15), v(0.76, 0.36, 0.22), v(0.88, 0.28, 0.42)]; rs = [0.20, 0.145, 0.100, 0.066, 0.026]
    for i in range(4): d = smin(d, cone(P, pts[i], pts[i + 1], rs[i], rs[i + 1]), 0.05)

    def skin(Q):
        t = q0(Q); q = hl(Q); z = q[:, 2]
        c = np.tile(LIGHT, (len(Q), 1)); c = mix(c, np.tile(DARK, (len(Q), 1)), step(-0.06, 0.20, Q[:, 1]))
        onhead = length(q * v(1, 1, 1.2)) < 0.47
        b = step(0.03, -0.04, belly(t)) * (bodyshape(t) < 0.03) * ~(onhead & (z > -0.24))
        g = np.abs(np.cos((t[:, 2] + 0.05) * math.pi / 0.125))
        c = mix(c, GOLD * (0.35 + 0.65 * step(0.0, 0.35, g))[:, None], b)
        hh = head(q, False); m = mouth(q)
        c[onhead & (m < 0.006) & (hh < -0.016)] = MOUTH
        c[onhead & (m < 0.0) & (hh < -0.03) & (z < -0.175)] = TONGUE
        return c
    obs.append(S.mesh(d, name + "_skin", material("MonsterSkin", rough=0.42, bump=0.40, scale=21, kind="scales", sss=0.05, blotch=0.35, coat=0.15), skin))
    for i, e in enumerate(eyes):
        look = H @ unit((-0.10 * np.sign(e[0]) + 0.10 * s0, -1, -0.02))
        obs.append(eyeball(name + "_eye%d" % i, Hc + H @ e, ER, look, (0.80, 0.07, 0.01), white=(0.95, 0.80, 0.30), iris_deg=30, pupil_deg=17, slit=True))

    # ---- fangs, claws and the ridge of spikes
    k = None
    def add(o):
        nonlocal k
        k = o if k is None else np.minimum(k, o)
    for a, r, l in ((-0.215, 0.027, 0.075), (-0.135, 0.030, 0.105), (-0.048, 0.024, 0.062), (0.048, 0.024, 0.062), (0.135, 0.030, 0.105), (0.215, 0.027, 0.075)):
        y = -0.155 - 0.225 * math.sqrt(max(0, 1 - (a / 0.335) ** 2)); top = v(a, y, -0.088 + 0.55 * a * a)
        add(cone(P, Hc + H @ top, Hc + H @ (top + v(0, 0.012, -l)), r, 0.005))
    for a in (-0.165, 0.165):
        y = -0.140 - 0.225 * math.sqrt(1 - (a / 0.335) ** 2); lo = v(a, y, -0.200 + 1.5 * a * a)
        add(cone(P, Hc + H @ lo, Hc + H @ (lo + v(0, 0, 0.062)), 0.024, 0.005))
    for a, b, r in claws: add(cone(P, a, b, r, 0.006))
    for y, z, l, r in ((-0.10, 0.235, 0.115, 0.050), (0.09, 0.235, 0.150, 0.058), (0.25, 0.130, 0.140, 0.055)):
        dr = unit((0, 0.55 + y, 1.0)); a = Hc + H @ v(0, y, z); add(cone(P, a, a + H @ dr * l, r, 0.008))
    for sx in (1, -1):
        a = Hc + H @ v(sx * 0.275, 0.02, 0.165); add(cone(P, a, a + H @ unit((sx * 0.75, 0.2, 0.75)) * 0.155, 0.052, 0.008))
    for i in range(1, 4):
        m = (pts[i] + pts[i + 1]) / 2 if i < 3 else pts[3]; r = (rs[i] + rs[min(i + 1, 4)]) / 2
        add(cone(P, m + v(0, 0, r * 0.7), m + v(0.03, 0, r + 0.075), 0.036, 0.006))
    obs.append(S.mesh(k, name + "_claws", material("Claw", rough=0.30, colour=(0.86, 0.76, 0.56), coat=0.4)))
    return gather(name, obs, x)
