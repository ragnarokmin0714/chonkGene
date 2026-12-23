# Other styles for the fox's human form (Roger, 2026-12-01: 「人形九尾還是
# 覺得很怪，很不符合肉肉賴桌的風格」: a slim chibi girl among round plush
# animals). He took a and c, beside the one made in Blender (2026-12-23:
# 「原本的可以保留、再加 A C 供使用者選」): the app's 圓滾滾 and 狐毛連帽
# (`HumanLook`). b stays a proposal.
#
#   python3 gen_human_styles.py a > human_round.ron
#   python3 gen_human_styles.py c > human_hood.ron
#
# To look at one:
#
#   HUMAN_RON=<file> cargo run -p chonkgene-render --example mesh -- \
#       still fox-human <out dir> 3 white
#
# All three are made as the animals are (round parts melting into each
# other, soft fur, no shine), with her beast form's plumes and ears, always
# in her robe:
#
# a  round chibi: still the girl, her head as big as the rest of her, her
#    hair a few fat locks, a puffed-up robe, mitten hands, white socks
# b  plush doll: a round doll with no neck, her padded robe down to the
#    floor, hair a fleece bonnet, the animals' eyes and smile
# c  fox hood: a little spirit in a white fox-fur hood and cape, her face
#    looking out of it; from any distance, her beast form stood up
import math
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_tails  # noqa: E402

FLOOR = -1.1
HERE = os.path.dirname(os.path.abspath(__file__))
# Her colours by the names the cord's twist looks for (mesh/locks.rs).
RENAMED = {"sash": "rope", "gold": "braid"}


def add(a, b, k=1.0):
    return tuple(x + y * k for x, y in zip(a, b))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def norm(v):
    length = math.sqrt(dot(v, v))
    return tuple(c / length for c in v)


def frame(d, n):
    """Euler angles (degrees, as M3::euler) taking a part's +y along `d`
    and, as near as can be, its +z along `n`."""
    d = norm(d)
    n = norm(add(n, d, -dot(n, d)))
    a = math.asin(max(-1.0, min(1.0, -n[1])))
    b = math.atan2(n[0], n[2])
    v = (math.cos(b) * d[0] - math.sin(b) * d[2], d[1], math.sin(b) * d[0] + math.cos(b) * d[2])
    v = (v[0], math.cos(a) * v[1] + math.sin(a) * v[2])
    return (math.degrees(a), math.degrees(b), math.degrees(math.atan2(-v[0], v[1])))


def num(c):
    return "0" if abs(c) < 5e-4 else f"{c:.3f}".rstrip("0").rstrip(".")


def vec(v):
    return "(" + ", ".join(num(c) for c in v) + ")"


class Doll:
    """The parts of one style, and where its bones turn."""

    def __init__(self):
        self.parts = []
        self.pivots = {}

    def part(self, name, bone, shape, at, color, zone, rot=None, blend=0.0, gloss=0.0, fuzz=None, mirror=False,
             marks=(), style=None):
        s = f'        (name: "{name}", bone: "{bone}", shape: {shape}, at: {vec(at)}, '
        if rot:
            s += f"rot: {vec(rot)}, "
        s += f'blend: {num(blend)}, color: "{color}", zone: "{zone}"'
        if gloss:
            s += f", gloss: {num(gloss)}"
        if fuzz is not None:
            s += f", fuzz: {num(fuzz)}"
        if mirror:
            s += ", mirror: true"
        if style:
            s += f', style: Some("{style}")'
        if marks:
            s += ", marks: [" + ", ".join(
                f'(at: {vec(at_)}, radii: {vec(r)}, color: "{c}", soft: {num(soft)})' for at_, r, c, soft in marks) + "]"
        self.parts.append(s + "),")

    def ball(self, name, bone, r, at, color, zone, **more):
        r = r if isinstance(r, tuple) else (r, r, r)
        self.part(name, bone, f"Ellipsoid({vec(r)})", at, color, zone, **more)

    def ring(self, name, bone, major, minor, at, color, zone, **more):
        self.part(name, bone, f"Torus(major: {num(major)}, minor: {num(minor)})", at, color, zone, **more)

    def lock(self, name, bone, path, radii, out, color, zone="head", flat=1.3, blend=0.03, first=0.06, **more):
        """A fat lock along `path`, a cone from each point to the next, flat
        against the way `out(point)` faces."""
        for i, (p, q) in enumerate(zip(path, path[1:])):
            d = add(q, p, -1.0)
            self.part(name if i == 0 else f"{name}_{i + 1}", bone,
                      f"Cone(r1: {num(radii[i])}, r2: {num(radii[i + 1])}, h: {num(math.sqrt(dot(d, d)))}, flat: {num(flat)})",
                      p, color, zone, rot=frame(d, out(add(p, d, 0.5))), blend=first if i == 0 else blend, **more)


def on(c, r, turn, up, off=0.0):
    """On the ellipsoid (c, r): `turn` degrees to her left of straight
    ahead, `up` degrees above level, `off` out from it."""
    t, u = math.radians(turn), math.radians(up)
    e = (math.sin(t) * math.cos(u), math.sin(u), math.cos(t) * math.cos(u))
    p = tuple(ci + ri * ei for ci, ri, ei in zip(c, r, e))
    return add(p, norm(tuple(ei / ri for ei, ri in zip(e, r))), off)


def away(c):
    return lambda p: add(p, c, -1.0)


def ears(d, at, tilt, k, color="fur"):
    """Her beast form's ears (sheet.ron), `k` times as big."""
    for side, s in (("l", 1.0), ("r", -1.0)):
        bone = f"ear_{side}"
        base = (s * at[0], at[1], at[2])
        turn = (-6.0, 0.0, -s * tilt)
        a = math.radians(tilt)
        along = (s * math.sin(a), math.cos(a), 0.0)
        across = (s * math.cos(a), -math.sin(a), 0.0)
        d.pivots[bone] = base
        d.part(f"ear_{side}", bone, f"Cone(r1: {num(0.29 * k)}, r2: {num(0.05 * k)}, h: {num(0.7 * k)}, flat: 1.6)",
               base, color, "head", rot=turn, blend=0.08,
               marks=[((0, 0.33 * k, 0.13 * k), (0.2 * k, 0.4 * k, 0.13 * k), "blush", 0.35)])
        for i, (x, h, lean) in enumerate(((-0.1, 0.2, -8.0), (0.0, 0.3, 0.0), (0.12, 0.2, 9.0))):
            p = add(add(base, along, (0.12 - 0.25 * abs(x)) * k), across, x * k)
            d.part(f"ear_fluff_{side}{i + 1}", bone,
                   f"Cone(r1: {num(0.09 * k)}, r2: {num(0.025 * k)}, h: {num(h * k)}, flat: 1.4)",
                   (p[0], p[1], p[2] + 0.1 * k), "fluff", "head", rot=(-6.0, 0.0, -s * (tilt + lean)), blend=0.03)


def bell(d, at, k):
    d.pivots["bell"] = (at[0], at[1] + 0.14 * k, at[2])
    d.ball("bell", "bell", 0.15 * k, at, "braid", "belly", blend=0.01, gloss=0.8, fuzz=0.0, marks=[
        ((0, 0, 0.12 * k), (0.15 * k, 0.012, 0.1 * k), "ink", 0.3),
        ((0, -0.07 * k, 0.12 * k), (0.016, 0.05 * k, 0.06 * k), "ink", 0.3)])


def bow(d, at, k, color="rope", bone="body", zone="belly", lean=35.0, tag="", style=None):
    """Two fat loops, wide at their ends, and a knot."""
    more = dict(style=style)
    bone_, bone = bone, f"{bone}{tag}"
    for s in (1.0, -1.0):
        d.part(f"bow_{'l' if s > 0 else 'r'}_{bone}", bone_,
               f"Cone(r1: {num(0.04 * k)}, r2: {num(0.085 * k)}, h: {num(0.13 * k)}, flat: 1.7)",
               (at[0] + s * 0.03 * k, at[1] + 0.005 * k, at[2]), color, zone, rot=(0.0, 0.0, -s * 78.0), blend=0.01, fuzz=0.3,
               **more)
        d.part(f"bow_end_{'l' if s > 0 else 'r'}_{bone}", bone_,
               f"Cone(r1: {num(0.03 * k)}, r2: {num(0.045 * k)}, h: {num(0.17 * k)}, flat: 1)",
               at, color, zone, rot=(0.0, 0.0, 180.0 + s * lean), blend=0.02, fuzz=0.3, **more)
    d.ball(f"bow_knot_{bone}", bone_, 0.055 * k, at, color, zone, blend=0.02, fuzz=0.3, **more)


def collar(d, points, r, bone="body"):
    """The robe's crossed collar: a fat roll of trim along `points`."""
    for i, (p, q) in enumerate(zip(points, points[1:])):
        v = add(q, p, -1.0)
        d.part(f"collar_{i}", bone, f"Capsule(to: {vec(v)}, r: {num(r)})", p, "trim", "belly", blend=0.015, fuzz=0.3)


def tails(d, base, length, wide, spread, puff):
    """Her beast form's nine plumes from `base`, and the puff they grow out
    of."""
    d.ball("rootpuff", "hips", puff, (base[0], base[1], base[2] + 0.05), "fur", "bottom", blend=0.1)
    pivots, parents, parts, low = gen_tails.ron(
        lambda i: gen_tails.line(i, base, length, spread), lambda q: gen_tails.radius(q, wide), tinted=True)
    print(f"lowest of the tails: {low:.2f}", file=sys.stderr)
    return pivots, parents, [p.replace('zone: "bottom"', 'zone: "tail"') for p in parts]


def a():
    """Round chibi."""
    d = Doll()
    c, r = (0.0, 0.34, 0.0), (0.68, 0.6, 0.58)
    away_ = away(c)
    d.ball("head", "head", r, c, "skin", "head", fuzz=0.15)
    d.ball("mouth", "head", (0.2, 0.13, 0.12), (0, 0.06, 0.47), "skin", "chin", blend=0.12, fuzz=0.15)
    # A dot of a nose: what she eats and drinks is held under it.
    d.ball("nose", "head", (0.034, 0.025, 0.02), (0, 0.17, 0.565), "skin", "head", blend=0.02, fuzz=0.0)
    d.ball("cheek", "head", (0.22, 0.19, 0.19), (0.33, 0.13, 0.31), "skin", "cheek", blend=0.16, fuzz=0.15, mirror=True)
    # Her hair: a cap, five fat locks for a fringe, one down each cheek, a
    # round bob behind.
    hc, hr = (0.0, 0.45, -0.13), (0.76, 0.66, 0.66)
    d.ball("hair_cap", "head", hr, hc, "hair", "head", blend=0.02, fuzz=0.5)
    for i, (t0, t1, u1, w) in enumerate(((22, -64, 6, 0.16), (22, -36, 15, 0.17), (22, -8, 22, 0.16), (22, 24, 21, 0.17),
                                         (22, 54, 10, 0.17))):
        path = [on(hc, hr, t0 + (t1 - t0) * 0.25, 62, -0.06), on(hc, hr, t0 + (t1 - t0) * 0.75, 38, -0.02),
                on(c, r, t1, u1 + 12, 0.045), on(c, r, t1 * 1.04, u1, 0.01)]
        d.lock(f"hair_fringe{i}", "head", path, [0.12, w, 0.8 * w, 0.03], away_, "hair", fuzz=0.5, flat=1.5)
    for s, side in ((1.0, "l"), (-1.0, "r")):
        path = [(s * 0.6, 0.5, 0.12), (s * 0.71, 0.2, 0.14), (s * 0.69, -0.06, 0.16), (s * 0.55, -0.26, 0.2)]
        d.pivots[f"hair_{side}"] = path[0]
        d.lock(f"hair_side_{side}", f"hair_{side}", path, [0.13, 0.17, 0.13, 0.03], lambda p, s=s: (s, 0.0, 0.3), "hair",
               fuzz=0.5, flat=1.3)
    d.pivots["hair_b"] = (0, 0.6, -0.5)
    d.ball("hair_back", "hair_b", (0.66, 0.5, 0.36), (0, 0.16, -0.4), "hair", "head", blend=0.1, fuzz=0.5)
    # Tied up, a bob behind; let down, or half of it, long over her back.
    for style in ("ponytail", "twintails", "princess", "loose"):
        long = style in ("princess", "loose")
        for i, t in enumerate((-100, -66, -33, 0, 33, 66, 100)):
            p = on((0, 0.12, -0.3), (0.66, 0.5, 0.44), 180 + t, -12)
            q = on((0, 0.12, -0.3), (0.62, 0.5, 0.42), 180 + t * 1.02, -58)
            path, radii = [p, q], [0.19, 0.05]
            if long:
                path = [p, (1.04 * p[0], -0.16, 1.02 * p[2]), (0.98 * p[0], -0.44 + 0.03 * (i % 2), 0.98 * p[2])]
                radii = [0.2, 0.17, 0.045]
            d.lock(f"hair_end{i}_{style}", "hair_b", path, radii, away((0, 0.1, -0.3)), "hair", fuzz=0.5, flat=1.4,
                   first=0.08, style=style)
    ears(d, (0.42, 0.86, -0.08), 22.0, 0.86, "hair")
    back = lambda p: (0.0, 0.2, -1.0)
    # 綁單馬尾: gathered high behind with her red cord, a fat tail of hair.
    d.lock("hair_pony", "hair_b", [(0, 0.88, -0.6), (0.02, 0.84, -0.86), (0.08, 0.54, -0.98), (0.04, 0.2, -0.96), (0.12, -0.04, -0.9)],
           [0.11, 0.18, 0.2, 0.15, 0.03], back, "hair", fuzz=0.5, flat=1.2, style="ponytail")
    bow(d, (0.0, 0.93, -0.66), 1.5, "ribbon", "hair_b", "head", style="ponytail")
    # 綁雙馬尾: a bunch either side, sprung out from its band.
    for s, side in ((1.0, "l"), (-1.0, "r")):
        path = [(s * 0.64, 0.66, -0.2), (s * 0.88, 0.7, -0.24), (s * 1.02, 0.42, -0.22), (s * 0.98, 0.06, -0.16),
                (s * 1.06, -0.18, -0.12)]
        d.lock(f"hair_bunch_{side}", f"hair_{side}", path, [0.1, 0.17, 0.19, 0.14, 0.03], lambda p, s=s: (0.0, 0.0, 1.0), "hair",
               fuzz=0.5, flat=1.2, style="twintails")
        d.ring(f"hair_band_{side}", f"hair_{side}", 0.105, 0.045, (s * 0.7, 0.68, -0.21), "ribbon", "head", rot=(0, 0, s * 84.0),
               blend=0.01, fuzz=0.3, style="twintails")
    # 公主頭: a roll from either temple to a bow behind.
    for s, side in ((1.0, "l"), (-1.0, "r")):
        path = [on(hc, hr, s * t, u, 0.0) for t, u in ((62, 14), (95, 13), (135, 12), (172, 12))]
        d.lock(f"hair_roll_{side}", "head", path, [0.06, 0.09, 0.09, 0.08], away_, "hair", fuzz=0.5, flat=1.0, style="princess")
    bow(d, (0.0, 0.59, -0.86), 1.5, "ribbon", "hair_b", "head", tag="_low", style="princess")
    # The robe: puffed up like a bell, a fat roll round its hem.
    # (Its underside level with the hem, for her feet to show apart under it
    # and the hem to come down to the floor when she sits; a cone's end is
    # round.)
    d.part("robe", "body", "Cone(r1: 0.41, r2: 0.27, h: 0.24, flat: 1.08)", (0, -0.44, 0), "robe", "belly", fuzz=0.4)
    d.ball("robe_skirt", "body", (0.56, 0.2, 0.53), (0, -0.69, 0), "robe", "belly", blend=0.12, fuzz=0.4)
    d.ring("hem", "body", 0.5, 0.062, (0, -0.82, 0), "trim", "belly", blend=0.02, fuzz=0.4)
    d.ring("hem_gold", "body", 0.545, 0.02, (0, -0.765, 0), "braid", "belly", blend=0.01, fuzz=0.2)
    collar(d, [(0.2, -0.2, 0.2), (0.1, -0.3, 0.32), (-0.06, -0.42, 0.395)], 0.05)
    collar_r = [(-0.2, -0.2, 0.2), (-0.12, -0.28, 0.3), (-0.03, -0.37, 0.36)]
    for i, (p, q) in enumerate(zip(collar_r, collar_r[1:])):
        d.part(f"collar_r{i}", "body", f"Capsule(to: {vec(add(q, p, -1.0))}, r: 0.045)", p, "trim", "belly", blend=0.015, fuzz=0.3)
    d.ring("sash", "body", 0.405, 0.07, (0, -0.5, 0.0), "rope", "belly", blend=0.02, fuzz=0.3)
    d.ring("cord", "body", 0.445, 0.042, (0, -0.5, 0.0), "rope", "belly", blend=0.01, fuzz=0.2)
    bow(d, (0.0, -0.5, 0.5), 1.15)
    bell(d, (0.0, -0.64, 0.53), 0.62)
    # (held out, clear of the robe: baked touching it, its hem's roll came
    # up with a hand)
    arms(d, (0.3, -0.3, 0.02), (0.65, -0.41, 0.09), 0.13, 0.18, 0.105)
    legs(d, 0.21, -0.86, 0.13, (0.155, 0.115, 0.2))
    d.pivots.update({"body": (0, -0.6, 0), "hips": (0, -0.62, 0), "head": (0, -0.18, 0)})
    face = ('chibi: true, forehead: Some("mark"), paint: 0.16, '
            'eye: (at: (0.5, -0.17), r: (0.21, 0.22), iris: Some(("iris", 0.62))), '
            'blush: (at: (0.62, -0.5), r: (0.17, 0.1), color: "blush")')
    return d, tails(d, (0.0, -0.42, -0.42), 1.7, 0.92, 104.0, (0.28, 0.26, 0.26)), face


def arms(d, shoulder, cuff, r0, r1, hand, color="robe", trim="trim", mitten="skin", trimmed=True):
    """Short puffed sleeves, a roll of trim round each, mitten hands."""
    for s, side in ((1.0, "l"), (-1.0, "r")):
        p, q = (s * shoulder[0], shoulder[1], shoulder[2]), (s * cuff[0], cuff[1], cuff[2])
        v = add(q, p, -1.0)
        length = math.sqrt(dot(v, v))
        rot = frame(v, (0.0, 0.0, 1.0))
        d.pivots[f"arm_{side}"] = p
        d.pivots[f"fore_{side}"] = add(p, v, 0.5)
        d.part(f"sleeve_{side}", f"arm_{side}", f"Cone(r1: {num(r0)}, r2: {num((r0 + r1) / 2)}, h: {num(length * 0.5)}, flat: 1)",
               p, color, "wing", rot=rot, blend=0.06, fuzz=0.4)
        d.part(f"sleeve_end_{side}", f"fore_{side}", f"Cone(r1: {num((r0 + r1) / 2)}, r2: {num(r1)}, h: {num(length * 0.36)}, flat: 1)",
               add(p, v, 0.5), color, "wing", rot=rot, blend=0.04, fuzz=0.4)
        if trimmed:
            d.ring(f"cuff_{side}", f"fore_{side}", r1 * 0.86, 0.045, add(p, v, 1.12), trim, "wing", rot=rot, blend=0.015, fuzz=0.3)
        d.ball(f"hand_{side}", f"fore_{side}", (hand, hand * 1.05, hand), add(p, v, 1.12 + hand * 0.75 / length), mitten, "wing",
               blend=0.01, fuzz=0.2)
        thumb = add(add(p, v, 1.12 + hand * 0.7 / length), (-s * 0.35 * hand, 0.15 * hand, 0.95 * hand))
        d.ball(f"thumb_{side}", f"fore_{side}", hand * 0.42, thumb, mitten, "wing", blend=0.04, fuzz=0.2)


def legs(d, x, top, r, foot, sock="fluff"):
    for s, side in ((1.0, "l"), (-1.0, "r")):
        d.pivots[f"leg_{side}"] = (s * x, top + 0.1, 0.0)
        d.part(f"leg_{side}", f"leg_{side}", f"Capsule(to: {vec((0, FLOOR + 0.12 - top, 0))}, r: {num(r)})", (s * x, top, 0.0),
               sock, "paw", fuzz=0.4)
        d.ball(f"foot_{side}", f"leg_{side}", foot, (s * x, FLOOR + foot[1], 0.06), sock, "paw", blend=0.08, fuzz=0.4)


def b():
    """Plush doll."""
    d = Doll()
    c, r = (0.0, 0.3, 0.02), (0.74, 0.62, 0.6)
    d.ball("head", "head", r, c, "skin", "head", fuzz=0.5)
    d.ball("mouth", "head", (0.17, 0.11, 0.1), (0, 0.13, 0.57), "skin", "chin", blend=0.12, fuzz=0.5)
    d.ball("cheek", "head", (0.22, 0.19, 0.19), (0.35, 0.1, 0.35), "skin", "cheek", blend=0.16, fuzz=0.5, mirror=True)
    # A fleece bonnet of hair: a cap, and a roll of curls round her face.
    hc, hr = (0.0, 0.42, -0.12), (0.8, 0.66, 0.66)
    d.ball("hair_cap", "head", hr, hc, "hair", "head", blend=0.03, fuzz=1.0)
    for i in range(9):
        t = -128 + 32 * i
        x, y = math.sin(math.radians(t)), math.cos(math.radians(t))
        p = (0.68 * x, 0.32 + 0.3 * y, 0.42 - 0.32 * x * x)
        k = 0.24 + 0.025 * math.sin(2.7 * i)
        d.ball(f"hair_curl{i}", "head" if y > 0 else ("hair_l" if x > 0 else "hair_r"), (k, k, 0.7 * k), p, "hair", "head",
               blend=0.035, fuzz=1.0)
    d.pivots["hair_l"], d.pivots["hair_r"], d.pivots["hair_b"] = (0.6, 0.4, 0.1), (-0.6, 0.4, 0.1), (0, 0.4, -0.5)
    for i, (t, u) in enumerate([(130, -8), (165, -14), (195, -14), (230, -8), (148, -40), (180, -44), (212, -40)]):
        p = on((0, 0.32, -0.1), (0.7, 0.56, 0.6), t, u)
        d.ball(f"hair_puff{i}", "hair_b", 0.22, p, "hair", "head", blend=0.08, fuzz=1.0)
    ears(d, (0.42, 0.9, -0.04), 20.0, 0.88, "hair")
    # The robe: one round padded coat to the floor, only her toes showing.
    d.ball("robe", "body", (0.6, 0.56, 0.54), (0, -0.52, 0), "robe", "belly", blend=0.1, fuzz=0.8)
    d.part("robe_skirt", "body", "Cone(r1: 0.5, r2: 0.4, h: 0.3, flat: 1.08)", (0, -0.66, 0), "robe", "belly", blend=0.14, fuzz=0.8)
    d.ring("hem", "body", 0.47, 0.075, (0, -0.98, 0), "trim", "belly", blend=0.03, fuzz=0.7)
    collar(d, [(0.4, -0.16, 0.3), (0.22, -0.24, 0.45), (0.0, -0.36, 0.535), (-0.16, -0.5, 0.545)], 0.065)
    d.part("collar_under", "body", f"Capsule(to: {vec((0.24, -0.1, 0.14))}, r: 0.06)", (-0.36, -0.17, 0.33), "trim", "belly",
           blend=0.015, fuzz=0.3)
    d.ring("cord", "body", 0.585, 0.06, (0, -0.56, 0.0), "rope", "belly", rot=(3, 0, 0), blend=0.01, fuzz=0.4)
    bow(d, (0.0, -0.6, 0.62), 1.5)
    bell(d, (0.0, -0.76, 0.65), 0.8)
    arms(d, (0.46, -0.32, 0.1), (0.68, -0.52, 0.26), 0.15, 0.17, 0.11)
    legs(d, 0.23, -0.9, 0.12, (0.17, 0.12, 0.2))
    for s in (1.0, -1.0):
        side = "l" if s > 0 else "r"
        d.ball(f"toe_{side}", f"leg_{side}", (0.17, 0.115, 0.16), (s * 0.23, FLOOR + 0.115, 0.44), "fluff", "paw", blend=0.0, fuzz=0.8)
    d.pivots.update({"body": (0, -0.6, 0), "hips": (0, -0.62, 0), "head": (0, -0.14, 0)})
    face = ('forehead: Some("mark"), paint: 0.16, '
            'eye: (at: (0.4, -0.15), r: (0.15, 0.175), iris: Some(("iris", 0.66))), '
            'blush: (at: (0.62, -0.36), r: (0.16, 0.1), color: "blush")')
    return d, tails(d, (0.0, -0.4, -0.5), 1.75, 0.95, 104.0, (0.3, 0.28, 0.26)), face


def c():
    """Fox hood."""
    d = Doll()
    # The hood: her beast form's own head, ears and cheek fluff, and her
    # face looking out of it.
    c, r = (0.0, 0.3, 0.12), (0.6, 0.5, 0.54)
    d.ball("head", "head", r, c, "skin", "head", fuzz=0.2)
    d.ball("mouth", "head", (0.17, 0.11, 0.1), (0, 0.12, 0.59), "skin", "chin", blend=0.12, fuzz=0.2)
    d.ball("nose", "head", (0.03, 0.022, 0.02), (0, 0.23, 0.665), "skin", "head", blend=0.02, fuzz=0.0)
    d.ball("cheek", "head", (0.19, 0.16, 0.16), (0.27, 0.12, 0.43), "skin", "cheek", blend=0.14, fuzz=0.2, mirror=True)
    hc, hr = (0.0, 0.36, -0.08), (0.82, 0.7, 0.62)
    d.ball("hood", "head", hr, hc, "fur", "head", blend=0.02, fuzz=1.0)
    # A thick roll of fur round the hood's opening.
    rim = [(0.63 * math.sin(math.radians(t)), 0.33 + 0.55 * math.cos(math.radians(t))) for t in range(0, 360, 20)]
    for i, (x, y) in enumerate(rim):
        x2, y2 = rim[(i + 1) % len(rim)]
        z, z2 = (0.42 - 0.2 * (abs(q) / 0.63) ** 2 - 0.05 * max(0.0, p - 0.33) for q, p in ((x, y), (x2, y2)))
        d.part(f"hood_rim{i}", "head", f"Capsule(to: {vec((x2 - x, y2 - y, z2 - z))}, r: 0.13)", (x, y, z), "fluff", "head",
               blend=0.05, fuzz=1.0)
    for s in (1.0, -1.0):
        side = "l" if s > 0 else "r"
        for i, (x, y, h, turn) in enumerate(((0.6, 0.26, 0.3, 112), (0.54, 0.06, 0.32, 128), (0.4, -0.08, 0.28, 146))):
            d.part(f"cheek_tuft_{side}{i}", "head", f"Cone(r1: 0.2, r2: 0.05, h: {num(h)}, flat: 1.4)", (s * x, y, 0.16), "fluff",
                   "cheek", rot=(0, 0, -s * turn), blend=0.12, fuzz=1.0)
    ears(d, (0.44, 0.82, -0.08), 19.0, 1.0)
    # A few locks of her own hair under the hood.
    for i, (t0, t1, u1, w) in enumerate(((16, -46, 17, 0.15), (16, -14, 27, 0.16), (16, 20, 26, 0.16), (16, 48, 17, 0.15))):
        path = [on(c, r, t0 + (t1 - t0) * 0.4, 66, -0.02), on(c, r, t0 + (t1 - t0) * 0.85, 46, 0.02), on(c, r, t1, u1, 0.0)]
        d.lock(f"hair_fringe{i}", "head", path, [0.12, w, 0.05], away(c), "hair", fuzz=0.5, flat=1.4)
    d.pivots["hair_l"], d.pivots["hair_r"], d.pivots["hair_b"] = (0.6, 0.4, 0.1), (-0.6, 0.4, 0.1), (0, 0.4, -0.5)
    # The cape: fur over her shoulders, pointed locks round its edge.
    d.ball("cape", "body", (0.52, 0.34, 0.46), (0, -0.36, -0.02), "fur", "belly", blend=0.08, fuzz=1.0)
    for i in range(12):
        t = 15 + 30 * i
        p = on((0, -0.36, -0.02), (0.46, 0.3, 0.4), t, -4)
        q = on((0, -0.4, -0.02), (0.6, 0.3, 0.54), t, -46)
        d.lock(f"cape_tuft{i}", "body", [p, q], [0.15, 0.035], away((0, -0.4, 0)), "fluff" if i % 2 else "fur", "belly", flat=1.4,
               first=0.06, fuzz=1.0)
    # The robe under it.
    # (Level underneath, as `a`'s.)
    d.ball("robe", "body", (0.5, 0.3, 0.46), (0, -0.62, 0), "robe", "belly", blend=0.06, fuzz=0.5)
    d.ball("robe_skirt", "body", (0.51, 0.2, 0.48), (0, -0.75, 0), "robe", "belly", blend=0.1, fuzz=0.5)
    d.ring("hem", "body", 0.47, 0.06, (0, -0.88, 0), "trim", "belly", blend=0.02, fuzz=0.4)
    d.ring("hem_gold", "body", 0.52, 0.02, (0, -0.825, 0), "braid", "belly", blend=0.01, fuzz=0.2)
    d.part("robe_front", "body", f"Capsule(to: {vec((-0.03, -0.24, 0.03))}, r: 0.045)", (-0.02, -0.62, 0.455), "trim", "belly",
           blend=0.015, fuzz=0.3)
    # Her cord round the hood's neck, the bell on it.
    d.ring("cord", "body", 0.45, 0.062, (0, -0.2, 0.04), "rope", "belly", rot=(14, 0, 0), blend=0.02, fuzz=0.3)
    bow(d, (0.0, -0.34, 0.53), 1.3)
    bell(d, (0.0, -0.5, 0.56), 0.85)
    arms(d, (0.36, -0.4, 0.1), (0.7, -0.49, 0.2), 0.12, 0.15, 0.125, mitten="fluff")
    legs(d, 0.22, -0.9, 0.13, (0.17, 0.12, 0.2))
    d.pivots.update({"body": (0, -0.6, 0), "hips": (0, -0.62, 0), "head": (0, -0.16, 0)})
    face = ('forehead: Some("mark"), paint: 0.16, '
            'eye: (at: (0.41, -0.13), r: (0.17, 0.195), iris: Some(("iris", 0.66))), '
            'blush: (at: (0.62, -0.38), r: (0.15, 0.09), color: "blush")')
    return d, tails(d, (0.0, -0.36, -0.5), 1.9, 1.0, 112.0, (0.32, 0.3, 0.28)), face


PARENTS = {
    "hips": "body", "head": "body", "arm_l": "body", "arm_r": "body", "bell": "body", "fore_l": "arm_l",
    "fore_r": "arm_r", "ear_l": "head", "ear_r": "head", "hair_b": "head", "hair_l": "head", "hair_r": "head",
}


def model(style):
    """The whole model file: figure/figure.ron's coats and hair colours, the
    style's bones, parts and face."""
    d, (tail_pivots, tail_parents, tail_parts), face = style()
    src = open(os.path.join(HERE, "figure", "figure.ron"), encoding="utf-8").read()
    head = src[src.index("(\n    species"):src.index("    pivots: {")]
    head = re.sub(r"\n *//[^\n]*", "", head)
    for old, new in RENAMED.items():
        # (the coat and the hair called gold keep their name)
        head = re.sub(rf'(?<!name: )"{old}"', f'"{new}"', head)
    head = head.replace("bake_cell: 0.008", "bake_cell: 0.022,\n    locks: 0.16")
    head = re.sub(r"canvas: Some\(\([^)]*\)\)", "canvas: Some((5.8, 3.8))", head)
    out = [head, "    pivots: {\n"]
    out += [f'        "{k}": {vec(v)},\n' for k, v in d.pivots.items()]
    out += [p + "\n" for p in tail_pivots] + ["    },\n    parents: {\n"]
    out += [f'        "{k}": "{v}",\n' for k, v in PARENTS.items()]
    out += [p + "\n" for p in tail_parents] + ["    },\n    jiggles: [],\n    parts: [\n"]
    out += [p + "\n" for p in d.parts + tail_parts] + ["    ],\n"]
    out.append("    gait: (swing: 24, lift: 0.08, roll: 4, twist: 6, nod: 3, diagonal: false, neck: 1.0, tails_back: 0.15),\n")
    out.append(f'    face: (on: "head", mouth_on: Some("mouth"), nose: (0, -0.1, 0.6), ink: "ink", {face}),\n)\n')
    return "".join(out)


if __name__ == "__main__":
    print(model({"a": a, "b": b, "c": c}[sys.argv[1]]), end="")
