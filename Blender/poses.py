"""The pictures of Repton and the monster, by the names the game uses."""
import math
def d(deg, out=0.0):
    """A limb hanging down, swung forward (towards -Y) by an angle and out to the side."""
    a = math.radians(deg); return (out, -math.sin(a), -math.cos(a))

def leg(th, sh, foot, out): return (d(th, out), d(sh, out * 0.3), (0, foot))
def walk(lth, lsh, lf, rth, rsh, rf, la, lb, ra, rb, lean):
    return dict(yaw=64, lean=lean, head=(-14, 0, 0), look=(-6, 0),
                legs=dict(L=leg(lth, lsh, lf, 0.03), R=leg(rth, rsh, rf, -0.03)),
                arms=dict(L=(d(la, 0.30), d(lb, 0.10)), R=(d(ra, -0.30), d(rb, -0.10))),
                palm=dict(L=(0, 1, 0), R=(0, -1, 0)))

STEP_A = walk(36, 14, -12, -20, -52, 30, -62, -30, 38, 92, 5)
PASS_A = walk(4, -8, 0, 26, -48, 22, -12, 22, 10, 55, 3)
STEP_B = walk(-20, -52, 30, 36, 14, -12, 38, 92, -46, -12, 5)
PASS_B = walk(26, -48, 22, 4, -8, 0, 10, 55, -12, 22, 3)

def swap(p):
    """The other foot forward."""
    o = {"L": "R", "R": "L"}; f = lambda t: (-t[0], *t[1:])
    return dict(p, tilt=-p["tilt"], yaw=-p["yaw"], head=(-p["head"][0], *p["head"][1:]),
                arms={o[s]: tuple(f(t) for t in a) for s, a in p["arms"].items()}, palm={o[s]: tuple(-c for c in a) for s, a in p["palm"].items()},
                legs={o[s]: (f(a[0]), f(a[1]), (-a[2][0], a[2][1])) for s, a in p["legs"].items()})

def pace(lth, lsh, lf, rth, rsh, rf, la, lb, ra, rb, tilt, twist):
    """A step seen from in front: feet a little apart, arms clear of the body."""
    return dict(yaw=twist, tilt=tilt, lean=3, head=(-twist, 0, 0),
                legs=dict(L=(d(lth, 0.16), d(lsh, 0.02), (8, lf)), R=(d(rth, -0.16), d(rsh, -0.02), (-8, rf))),
                arms=dict(L=(d(la, 0.52), d(lb, 0.02)), R=(d(ra, -0.52), d(rb, -0.02))),
                palm=dict(L=(0.5, 1, 0), R=(0.5, -1, 0)))

STRIDE = pace(34, 10, -14, -22, -62, 34, -42, -14, 40, 84, 3, -9)
LIFT = pace(2, -4, 0, 46, -46, 16, -10, 18, 14, 44, 4, -3)
PACES = (STRIDE, LIFT, swap(STRIDE), swap(LIFT))
def away(p): return dict(p, yaw=p["yaw"] + 180, head=(p["head"][0], 4, 0))

def mirror(p):
    """The same pose the other way round, posed afresh so the light still comes from the left."""
    o = {"L": "R", "R": "L"}; f = lambda t: (-t[0], *t[1:])
    return dict(p, yaw=-p["yaw"], head=(-p["head"][0], *p["head"][1:]), look=(-p["look"][0], p["look"][1]),
                arms={o[s]: tuple(f(t) for t in a) for s, a in p["arms"].items()}, palm={o[s]: tuple(-c for c in a) for s, a in p["palm"].items()},
                legs={o[s]: (f(a[0]), f(a[1]), (-a[2][0], a[2][1])) for s, a in p["legs"].items()})

REPTON = {
    "repton_stand": {},
    "repton_stand_look_left": dict(head=(-52, 2, 0), look=(-8, 0)),
    "repton_stand_look_right": dict(head=(52, 2, 0), look=(8, 0)),
    "repton_stand_away": dict(yaw=180),
    "repton_walk_right_1": STEP_A, "repton_walk_right_2": PASS_A, "repton_walk_right_3": STEP_B, "repton_walk_right_4": PASS_B,
}
for i, p in enumerate((STEP_A, PASS_A, STEP_B, PASS_B), 1): REPTON["repton_walk_left_%d" % i] = mirror(p)
for i, p in enumerate(PACES, 1):
    REPTON["repton_walk_down_%d" % i] = p
    REPTON["repton_walk_up_%d" % i] = away(p)
MONSTER = {"monster_standing": {}, "monster_left_hand": dict(up="R"), "monster_right_hand": dict(up="L")}
