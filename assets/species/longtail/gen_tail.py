# Prints the long-tailed tit's tail for biped.ron: python3 gen_tail.py |
# python3 ../splice.py biped.ron
#
# Its two long feathers, black edged in white, as they were (each a flat
# ellipsoid 0.11 wide, 0.05 thick, 0.56 long either way, a little apart
# at the tips, cupped so the flat of them shows side on), now each a chain
# of flat round cones along the same outline, a bone each, so a wave
# can run down the tail (Roger's thirty-ninth pass, item 2: 「大福的尾巴
# 走路或跑步時會像波浪擺動一樣，具有飄逸感」). The soft white puff it
# grows from stays on the root bone.
import math
import sys

sys.path.insert(0, "..")
from tailgen import f

RADII = (0.11, 0.05, 0.56)
# Flat: the cones squeezed front to back (their z) to the feather's
# thickness.
FLAT = RADII[0] / RADII[1]
FEATHERS = [("l", (0.08, -0.7, -1.0), (10, 5, 30), 0.1), ("r", (-0.08, -0.7, -1.0), (10, -5, -30), -0.1)]
# From the root end, buried in the puff, out to the tip; a cone a bone
# (three bones of two cones each bent at sharp corners).
U = (0.5, -0.53)
N = 6
BONES = ["tail"] + [f"tail_{k}" for k in range(2, N + 1)]
ROOT = (0.0, -0.8, -0.42)


def rx(a):
    s, c = math.sin(a), math.cos(a)
    return [[1, 0, 0], [0, c, -s], [0, s, c]]


def ry(a):
    s, c = math.sin(a), math.cos(a)
    return [[c, 0, s], [0, 1, 0], [-s, 0, c]]


def rz(a):
    s, c = math.sin(a), math.cos(a)
    return [[c, -s, 0], [s, c, 0], [0, 0, 1]]


def mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def apply(m, v):
    return [sum(m[i][k] * v[k] for k in range(3)) for i in range(3)]


def euler(deg):
    # As M3::euler: roll about z, then pitch about x, then turn about y.
    x, y, z = (math.radians(d) for d in deg)
    return mul(ry(y), mul(rx(x), rz(z)))


def euler_of(m):
    # As M3::euler_of (rows a, b, c).
    a, b, c = m
    return [
        math.degrees(math.asin(max(-1.0, min(1.0, -b[2])))),
        math.degrees(math.atan2(a[2], c[2])),
        math.degrees(math.atan2(b[0], b[1])),
    ]


def width(u):
    return max(RADII[0] * math.sqrt(max(0.0, 1.0 - (u / RADII[2]) ** 2)), 0.02)


def r3(x):
    return round(x, 3)


# A cone's frame in a feather's: along its +y toward the tip (the
# feather's -z), squeezed along its z (the feather's thin y).
CONE = rx(math.radians(-90))
us = [U[0] + (U[1] - U[0]) * k / N for k in range(N + 1)]


def axis(centre, rot, u):
    return [c + d for c, d in zip(centre, apply(euler(rot), [0, 0, u]))]


pivots = [f'        "tail": {f(ROOT)},']
for k in range(1, N):
    mid = [(p + q) / 2 for p, q in zip(axis(*FEATHERS[0][1:3], us[k]), axis(*FEATHERS[1][1:3], us[k]))]
    pivots.append(f'        "{BONES[k]}": {f(mid)},')
parents = ['        "tail": "body",'] + [f'        "{BONES[k]}": "{BONES[k - 1]}",' for k in range(1, N)]
parts = []
for side, centre, rot, edge in FEATHERS:
    turn = euler_of(mul(euler(rot), CONE))
    for k in range(N):
        base = axis(centre, rot, us[k])
        h = us[k] - us[k + 1]
        # The white edge as it was, a stripe 0.1 out along the middle of
        # the feather (where the feather is narrower, it misses). Long
        # either way, so it carries on from cone to cone (each paints only
        # its own skin: as long as a cone, it thinned at every joint).
        mark = f'marks: [(at: ({edge}, {r3(h / 2)}, 0), radii: (0.03, 0.6, 0.08), color: "edge", soft: 0.15)]'
        parts.append(
            f'        (name: "tail_{side}{k + 1}", bone: "{BONES[k]}", shape: Cone(r1: {r3(width(us[k]))}, '
            f'r2: {r3(width(us[k + 1]))}, h: {r3(h)}, flat: {r3(FLAT)}), at: {f(base)},\n'
            f'            rot: {f(turn)}, blend: 0.02, color: "tail", fuzz: 0.2, gloss: 0.3, zone: "tail",\n'
            f"            {mark}),"
        )
parts.append(
    '        (name: "tail_root", bone: "tail", shape: Ellipsoid((0.18, 0.12, 0.2)), at: (0, -0.8, -0.46),\n'
    '            rot: (10, 0, 0), blend: 0.16, color: "down", zone: "bottom"),'
)
print("PIVOTS")
print("\n".join(pivots))
print("PARENTS")
print("\n".join(parents))
print("PARTS")
print("\n".join(parts))
