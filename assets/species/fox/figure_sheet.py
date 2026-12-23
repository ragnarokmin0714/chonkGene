# The fox's human form one-to-one with Roger's 三視圖 (inbox/Gemini_
# Generated_Image_九尾人與獸型(小)-三視圖.jpeg, 人型形態; 2026-12-23: 「還是跟
# 原本一比一還原的版本有很大的差距」), beside figure_blend.py's rounder one
# (「原本的可以保留」). Run as it is:
#
#   blender -b --factory-startup -P figure_sheet.py -- <out dir>
#
# The same tools, skeleton, coats and files as figure_blend.py; here are
# only what that picture has its own way:
#
# - her proportions: the head a third of her, not half; her legs a quarter;
# - her hair parted in the middle and let down, two long locks swept back
#   from the parting and flicking out at the temples, the forehead with the
#   seal showing between them, long locks over her shoulders in front;
# - tall ears, upright on their outer sides;
# - the robe: a high collar with a bell, a belt of woven bands, a wide
#   ribbon bow with a bell in it, the skirt in panels, slit over either leg,
#   over an underskirt of woven cloth; wide sleeves; scrolls embroidered at
#   the corners. Plain over the chest, as drawn;
# - her nine tails along the beast form's lines (gen_tails.py `SHEET`),
#   smaller.
#
# Measured in pixels of her front view cropped to 1000 high (floor 991, the
# hair's top 115, her middle at x 450): `H` and `B` turn those into the
# head's and the body's places before figure_blend.py's reshaping.
import math
import os
import sys

os.environ.setdefault("FIGURE_SHAPE", "0.9 1.03 1.63 0.884 1.14")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import figure_blend as fb  # noqa: E402
import gen_tails  # noqa: E402
from figure_blend import SHAPE, K, Vector, Y, lerp, piece, smoothstep  # noqa: E402

PX = 2.38 / 876  # world units a pixel of the picture, reshaped
BODY = (("body", 1.0),)


def world(rx, ry):
    return (rx - 450) * PX, (991 - ry) * PX + fb.FLOOR


def H(rx, ry, z=None, off=0.0):
    """On her head: the picture's (rx, ry), `z` forward; or on the hair's
    shell there, `off` out from it (straight down below its middle)."""
    x, y = world(rx, ry)
    x, y = x / SHAPE["head"], (y - fb.body_y(fb.NECK_Y)) / SHAPE["head"] + fb.NECK_Y
    if z is None:
        c, r = fb.SHELL_C, fb.SHELL_R
        k = 1.0 - (x / r.x) ** 2 - (max(0.0, y - c.y) / r.y) ** 2
        z = c.z + r.z * math.sqrt(max(k, 0.0)) + off
    return Vector((x, y, z))


def B(rx, ry, z=0.0):
    """On her body: the picture's (rx, ry), `z` forward."""
    x, y = world(rx, ry)
    lo, hi = fb.FLOOR, 2.0
    for _ in range(40):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if fb.body_y(mid) < y else (lo, mid)
    return Vector((x / SHAPE["wide"], lo, z))


def py_of(y):
    """The sheet height (figure_blend.py's pixels) of model height `y`."""
    return fb.SOLE_PX - (y - fb.FLOOR) / K


# ---- the robe -------------------------------------------------------------------
fb.ROBE = [
    (316, 30, 16, 26),
    (326, 48, 22, 34),
    (338, 62, 30, 40),
    (360, 68, 44, 46),
    (400, 70, 60, 48),
    (440, 71, 62, 50),
    (489, 72, 62, 52),
    (505, 80, 68, 62),
    (530, 95, 79, 78),
    (560, 110, 91, 93),
    (590, 126, 104, 107),
    (614, 138, 113, 117),
    (660, 158, 128, 134),
]
fb.HEM_FRONT, fb.HEM_BACK = 614, 619
fb.HEM_UP, fb.HEM_W = 12.0, 0.075
fb.FOLDS = 8
# The panels over it: how low they hang, where the slits are, their upper
# end (the picture's: the slits' points at (±94, 635); at the hem the front
# panel's corner at ±110, the side ones' at ±136).
PANEL_HEM = 594
SLIT_TOP = py_of(B(450, 636).y)
OVER = 0.02


def turn_at(x, py):
    """The turn (radians) of the robe's front at `x` across, height `py`."""
    return fb.front_at(x, Y(py))[1]


def slit(py, edge):
    """Where the slit's edge is at height `py`: `edge` 0 the front panel's,
    1 the side panel's."""
    t = max(0.0, (py - SLIT_TOP) / (PANEL_HEM - SLIT_TOP))
    return turn_at(lerp(94, (110, 137)[edge], t) * PX / SHAPE["wide"], max(py, 495))


def edging(py, a, b):
    return lambda u: fb.section(py, lerp(a, b, u))


def panel(first, last):
    """A panel of the skirt from the slit's edge `first(py)` round to
    `last(py)` (turns), from under the belt to its hem, turned in at its
    edges, the cloth's thickness."""
    top, n_al = 486, 56
    width = last(PANEL_HEM) - first(PANEL_HEM)
    n_ar = max(24, int(width / (2 * math.pi) * 200))
    rows = []
    for i in range(n_al + 1):
        py = lerp(top, PANEL_HEM, i / n_al)
        a, b = first(py), last(py)
        ring = [fb.section(py, a, 0.004)]
        ring += [fb.section(py, lerp(a, b, j / n_ar), OVER) for j in range(n_ar + 1)]
        ring += [fb.section(py, b, 0.004)]
        rows.append([fb.vert(p, "robe", gloss=0.08, fuzz=0.25, bones=fb.robe_bones(p)) for p in ring])
    a, b = first(PANEL_HEM), last(PANEL_HEM)
    under = [fb.section(PANEL_HEM - 2, lerp(a, b, min(max((j - 1) / n_ar, 0), 1)), 0.004) for j in range(n_ar + 3)]
    rows.append([fb.vert(p, "trim", gloss=0.1, bones=fb.robe_bones(p)) for p in under])
    first_face = len(fb.faces)
    fb.grid(rows, False, "robe")
    # Out from her.
    fa, fc, fd = fb.faces[first_face + (n_ar // 2) * 2 + 2 * (n_ar + 2) * 20]
    p = fb.verts[fa][0]
    n = (fb.verts[fc][0] - p).cross(fb.verts[fd][0] - p)
    if n.dot(Vector((p.x, 0.0, p.z))) < 0:
        fb.faces[first_face:] = [(x, z, y) for x, y, z in fb.faces[first_face:]]
    fb.ORIENTED.update(range(first_face, len(fb.faces)))


def hem_border(first, last):
    """The panel's own border, in from its edges: down one slit, along the
    hem, up the other."""
    inset, up, r = 0.03, 9.0, 0.035
    low = PANEL_HEM - up
    path = []
    n = 40
    for i in range(n):
        py = lerp(SLIT_TOP + 2, low - r / K, i / (n - 1))
        path.append((py, first(py) + inset / 0.36))
    a, b = first(low) + inset / 0.36, last(low) - inset / 0.36
    turn = r / 0.36
    corner = [(low - r / K * (1 - math.sin(t)), a + turn * (1 - math.cos(t)))
              for t in [math.pi / 2 * k / 8 for k in range(1, 9)]]
    path += corner
    m = max(30, int((b - a) * 40))
    path += [(low, lerp(a + turn, b - turn, k / m)) for k in range(1, m)]
    path += [(py, a + b - th) for py, th in reversed(corner)]
    for i in reversed(range(n)):
        py = lerp(SLIT_TOP + 2, low - r / K, i / (n - 1))
        path.append((py, last(py) - inset / 0.36))
    pts = [fb.section(py, th, OVER) for py, th in path]
    fb.band(pts, [fb.robe_normal(py, th) for py, th in path], 0.03, fb.robe_bones, lift=0.004, across=13)


FRONT = (lambda py: -slit(py, 0), lambda py: slit(py, 0))
ROUND = (lambda py: slit(py, 1), lambda py: 2 * math.pi - slit(py, 1))


def underskirt_colour(first_vertex):
    """Below the belt the robe under the panels is the woven cloth's
    colour."""
    for i in range(first_vertex, len(fb.verts)):
        v = fb.verts[i]
        if v[0].y < Y(495) and v[1] == "robe":
            fb.verts[i] = (v[0], "trim", "robe", 0.35) + v[4:]
            fb.LIGHT[i] = 0.85


plain_robe = fb.robe


def round_bell(c, r, bones):
    """A bell that is still round once she is reshaped (shorter than she
    is wide)."""
    first = len(fb.verts)
    fb.bell(c, r, bones)
    k = 1.06 * SHAPE["wide"] / SHAPE["body"]
    for i in range(first, len(fb.verts)):
        v = fb.verts[i]
        fb.verts[i] = (Vector((v[0].x, c.y + k * (v[0].y - c.y), v[0].z)),) + v[1:]


def bare_throat(first_vertex):
    """Inside the collar's opening, her skin."""
    foot = B(450, 412).y
    for i in range(first_vertex, len(fb.verts)):
        v = fb.verts[i]
        p = v[0]
        if v[1] == "robe" and p.z > 0 and p.y > foot and abs(p.x) < 0.006 + 0.62 * (p.y - foot):
            fb.verts[i] = (p, "skin", "skin", 0.0, 0.05, 0.0) + v[6:]


def robe():
    first = len(fb.verts)
    plain_robe()
    underskirt_colour(first)
    bare_throat(first)


# ---- embroidery -------------------------------------------------------------------
def thread(pts, bones, r=0.0055, color="trim"):
    fb.tube(pts, r, color, bones, sides=6, gloss=0.3)


def scroll(at, curls, bones):
    """Curls of thread: each ((x, y), radius, from, turns) in pixels of the
    picture, wound in to its middle; `at(x, y)` puts them on the cloth."""
    for (x, y), r, start, turns in curls:
        pts = []
        n = 26
        for k in range(n + 1):
            t = k / n
            a = math.radians(start) + 2 * math.pi * turns * t
            q = r * (1.0 - 0.78 * t)
            pts.append(at(x + q * math.cos(a), y + q * math.sin(a)))
        thread(pts, bones)


def on_skirt(rx, ry):
    p = B(rx, ry)
    py, th = fb.front_at(p.x, p.y)
    return fb.section(py, th, OVER + 0.003)


def skirt_embroidery():
    for s in (1, -1):
        at = lambda x, y, s=s: on_skirt(450 + s * x, y)
        # The front panel's corner, the side panel's, and a flower over the
        # slit's point.
        scroll(at, [((80, 693), 12, 180, 1.4), ((87, 668), 8, 90, -1.3), ((55, 702), 8, 0, 1.3)], fb.robe_bones)
        scroll(at, [((149, 673), 9, 0, -1.4)], fb.robe_bones)
        scroll(at, [((94, 617), 4.5, 90, 1.2), ((89, 625), 4, 180, -1.2), ((99, 625), 4, 0, 1.2)], fb.robe_bones)


# ---- the collar -------------------------------------------------------------------
LAPEL = [(410, 531), (424, 503), (446, 468), (472, 436), (497, 408), (511, 392)]
UNDER_LAPEL = [(389, 392), (408, 418), (430, 446), (447, 466)]


def borders():
    ths = [2 * math.pi * j / 720 for j in range(721)]
    first = len(fb.verts)

    def on(i, down, out):
        th = 2 * math.pi * i / 720
        return fb.section(fb.hem(th) - fb.HEM_UP + down / K, th, out)
    fb.band([fb.section(fb.hem(th) - fb.HEM_UP, th) for th in ths],
            [fb.robe_normal(fb.hem(th) - fb.HEM_UP, th) for th in ths], fb.HEM_W, fb.robe_bones, closed=True, on=on)
    fb.LIGHT.update((i, 0.95) for i in range(first, len(fb.verts)))
    for edge in (UNDER_LAPEL, LAPEL):
        flat = [B(x, y) for x, y in edge]
        at = [fb.front_at(x, y) for x, y in fb.catmull([(p.x, p.y) for p in flat], 16)]
        fb.band([fb.section(py, th, 0.004 if edge is LAPEL else 0.0) for py, th in at],
                [fb.robe_normal(py, th) for py, th in at], 0.075, fb.robe_bones)
    collar()
    panel(*FRONT)
    panel(*ROUND)
    hem_border(*FRONT)
    hem_border(*ROUND)
    skirt_embroidery()


def collar():
    """The high collar standing round her neck, open in front, its corners
    round, a bell at its foot."""
    low, high = fb.NECK_Y - 0.035, fb.NECK_Y + 0.055
    gap = math.radians(15)
    n = 90
    half = (high - low) / 2

    def at(th, k, r=0.0):
        """`k` 0 at its foot … 1 at its top."""
        out = lerp(0.128, 0.108, k) + r
        front = 0.5 + 0.5 * math.cos(th)
        return Vector((out * math.sin(th), lerp(low, high, k) - 0.03 * front ** 2, -0.02 + out * math.cos(th)))
    ths = [lerp(gap, 2 * math.pi - gap, j / n) for j in range(n + 1)]
    path = [at(th, 0.5) for th in ths]
    nrm = [Vector((math.sin(th), 0.12, math.cos(th))).normalized() for th in ths]
    fb.band(path, nrm, 2 * half, lambda q: BODY, lift=0.006)
    first = len(fb.faces)
    rows = [[fb.vert(at(th, k, -0.006), "trim", bones=BODY) for th in ths] for k in (1.0, 0.5, 0.0)]
    fb.grid([list(reversed(r)) for r in rows], False, "trim")
    a, b, c = fb.faces[first]
    p = fb.verts[a][0]
    if (fb.verts[b][0] - p).cross(fb.verts[c][0] - p).dot(Vector((p.x, 0, p.z + 0.02))) > 0:
        fb.faces[first:] = [(x, z, y) for x, y, z in fb.faces[first:]]
    fb.ORIENTED.update(range(first, len(fb.faces)))
    q = B(450, 430)
    py, th = fb.front_at(0.0, q.y)
    round_bell(fb.section(py, th, 0.045), 0.058, BODY)


# ---- the sleeves -------------------------------------------------------------------
def sleeve_at(s, t, a, out=0.0, ext=0.0):
    """Wide, its opening cut steeply: the underside reaches much further
    than the top."""
    sh, axis, side, fwd, length = fb.sleeve_frame(s)
    tt = min(t, 1.0)
    r = 0.085 + 0.1 * tt ** 1.3 + 0.01 * math.sin(math.pi * tt) + out
    r += 0.004 * t * math.sin(7 * a + 0.8)
    u, v = math.cos(a), math.sin(a)
    under = max(0.0, -u)
    reach = 0.105 * tt ** 3 * (0.5 - 0.5 * u)
    d = side * (u * r * (1.0 + 0.22 * under)) + fwd * (v * r * 0.9)
    return sh + axis * (length * t + ext + reach) + d - Vector((0, 0.05 * tt * tt * under, 0))


plain_cuff = fb.cuff


def cuff(s):
    plain_cuff(s)
    fore = ((f"fore_{'l' if s > 0 else 'r'}", 1.0),)
    # A thread beside the border, a wavy one inside it with a curl at
    # either end, in front and behind.
    thread([sleeve_at(s, 0.805, 2 * math.pi * j / 90, 0.0065) for j in range(91)], fore)
    for front in (1, -1):
        wave = []
        for k in range(61):
            t = k / 60
            a = front * math.radians(lerp(28, 152, t))
            wave.append(sleeve_at(s, 0.71 + 0.035 * math.sin(3.0 * 2 * math.pi * t) * math.sin(math.pi * t), a, 0.0065))
        thread(wave, fore)
        for deg, turn in ((24, -1), (156, 1)):
            curl = []
            for k in range(22):
                q = 1.0 - 0.75 * k / 21
                b = 2 * math.pi * 1.2 * k / 21
                curl.append(sleeve_at(s, 0.71 + 0.05 * q * math.cos(b) - 0.05,
                                      front * math.radians(deg + turn * 9 * q * math.sin(b)), 0.0065))
            thread(curl, fore)
    # The flower on her shoulder.
    arm = fb.sleeve_bones(s, 0.24)
    for t, deg, r, w in ((0.2, 40, 1.0, 1), (0.29, 52, 0.8, -1), (0.2, 64, 0.8, -1), (0.13, 52, 0.7, 1)):
        curl = []
        for k in range(24):
            q = r * (1.0 - 0.78 * k / 23)
            b = 2 * math.pi * 1.3 * k / 23
            curl.append(sleeve_at(s, t + 0.045 * q * math.cos(b),
                                  math.radians(deg + 13 * w * q * math.sin(b)), 0.003))
        thread(curl, arm)


# ---- the belt and the bow -----------------------------------------------------------
def sash():
    rows = []
    for i in range(9):
        y = lerp(fb.SASH_TOP, fb.SASH_BOT, i / 8)
        rows.append([fb.vert(p, "robe", gloss=0.12, fuzz=0.2) for p in fb.ring_path(y, 0.022 + (0.004 if 0 < i < 8 else 0))])
    fb.grid(rows, True, "robe")
    for k in (0.24, 0.76):
        y = lerp(fb.SASH_TOP, fb.SASH_BOT, k)
        py = py_of(y)
        ring = fb.ring_path(y, 0.027, 180)
        nrm = [Vector((p.x, 0.0, p.z)).normalized() for p in ring]
        del py
        fb.band(ring + ring[:1], nrm + nrm[:1], 0.082, lambda q: BODY, closed=True, lift=0.004)
    bow()


def bow():
    """A wide ribbon tied in a bow: two full loops pinched at the knot,
    creased from it, two ends hanging, cut slantwise; the bell in the
    middle."""
    face = fb.section(py_of(B(450, 560).y), 0.0, 0.05).z

    def z_at(x, out):
        """Round her waist as it goes out."""
        return face + out - 0.55 * x * x / 0.25
    for s in (1, -1):
        n_al, n_ar = 30, 40
        rows = []
        for i in range(n_al + 1):
            t = i / n_al
            rx = lerp(8, 79, t)
            top, bottom = 545 - 24 * smoothstep(0.0, 0.75, t) + 3 * t ** 3, 586 + 14 * smoothstep(0.0, 0.8, t)
            end = math.sqrt(max(0.0, 1.0 - smoothstep(0.86, 1.0, t) ** 2 * 0.97))
            mid, tall = (top + bottom) / 2, (bottom - top) / 2 * (0.55 + 0.45 * end)
            deep = lerp(0.03, 0.055, smoothstep(0.0, 0.5, t)) * end
            row = []
            for j in range(n_ar):
                a = 2 * math.pi * j / n_ar
                u, v = math.sin(a), math.cos(a)
                # Flat faces, round edges.
                u, v = math.copysign(abs(u) ** 0.8, u), math.copysign(abs(v) ** 0.8, v)
                crease = 0.5 + 0.5 * math.cos(3.0 * math.pi * u)
                much = (1.0 - smoothstep(0.35, 0.95, t)) * max(0.0, v)
                p = B(450 + s * rx, mid + tall * u)
                p.z = z_at(p.x, deep * v * (1.0 - 0.3 * much * (1.0 - crease)))
                i_v = fb.vert(p, "sash", gloss=0.2, fuzz=0.1, bones=BODY)
                fb.GROOVES[i_v] = 0.7 * much * (1.0 - crease)
                row.append(i_v)
            rows.append(row)
        first = len(fb.faces)
        caps = []
        for row in (rows[0], rows[-1]):
            c = sum((fb.verts[i][0] for i in row), Vector()) / n_ar
            caps.append(fb.vert(c, "sash", gloss=0.2, bones=BODY))
        fb.grid(rows, True, "sash", close_top=caps[0], close_bottom=caps[1])
        fb.face_out(first)
        # The end: from the knot down, widening, its cut slanting in.
        outer, inner = [(20, 588), (42, 610), (70, 633)], [(4, 588), (12, 625), (30, 672)]
        n_v, n_u = 24, 12
        front, back = [], []
        for i in range(n_v + 1):
            t = i / n_v
            o = [fb.catmull(outer, n_v)[min(2 * i, 2 * n_v)][k] for k in (0, 1)]
            q = [fb.catmull(inner, n_v)[min(2 * i, 2 * n_v)][k] for k in (0, 1)]
            f_row, b_row = [], []
            for j in range(n_u + 1):
                u = j / n_u
                p = B(450 + s * lerp(q[0], o[0], u), lerp(q[1], o[1], u))
                py, th = fb.front_at(p.x, p.y)
                puff = 0.03 * math.sin(math.pi * u) ** 0.8 * (1.0 - 0.5 * t) + 0.006 * math.sin(3 * math.pi * u)
                lift = lerp(0.075, 0.045, t) + puff
                f_row.append(fb.vert(fb.section(max(py, 470), th, lift), "sash", gloss=0.2, fuzz=0.1, bones=fb.robe_bones(p)))
                b_row.append(fb.vert(fb.section(max(py, 470), th, lift - 0.014), "sash", gloss=0.2, bones=fb.robe_bones(p)))
            front.append(f_row)
            back.append(b_row)
        first = len(fb.faces)
        ring = [f + list(reversed(b)) for f, b in zip(front, back)]
        fb.grid(ring, True, "sash")
        for row, flip in ((ring[0], False), (ring[-1], True)):
            for j in range(n_u):
                a, b, c, d = row[j], row[j + 1], row[-2 - j], row[-1 - j]
                fb.faces.extend([(a, c, b), (a, d, c)] if flip else [(a, b, c), (a, c, d)])
        fb.face_out(first)
    knot = B(450, 566)
    knot.z = face + 0.01
    fb.sphere(knot, Vector((0.055, 0.06, 0.04)), "sash", BODY, gloss=0.2)
    round_bell(Vector((0.0, knot.y, face + 0.05)), 0.064, (("bell", 1.0),))
    fb.PIVOTS["bell"] = Vector((0.0, knot.y + 0.06, face + 0.03))


# ---- her hair -------------------------------------------------------------------
fb.CURTAIN = [(0.5, 0.45, -0.46, -0.04), (0.3, 0.5, -0.48, -0.1), (0.04, 0.56, -0.5, -0.17),
              (-0.2, 0.5, -0.45, -0.19)]
fb.HAIR_TIPS = Y(490)


def swept():
    """Her front hair, off a parting in the middle: on either side a short
    lock curling in over the brow, two broad ones swept back from the
    parting past the temple, the end flicking out by her eye; then a wisp
    along the cheek and a long lock down over her shoulder in front."""
    for s in (1, -1):
        P = lambda dx, ry, off=0.0, s=s: H(450 + s * dx, ry, off=off)
        side = "l" if s > 0 else "r"

        def hang(t, side=side):
            w = smoothstep(0.1, 0.45, t)
            b = 0.45 * smoothstep(0.55, 0.9, t)
            return (("head", 1.0 - w), (f"hair_{side}", w * (1.0 - b)), ("body", w * b))
        out = lambda p, t, s=s: Vector((s * 0.55, 0.0, 0.85)).normalized()
        # Over the temple, behind the next.
        fb.tress([P(3, 124, -0.07), P(52, 134, -0.05), P(100, 168, -0.05), P(128, 215, -0.05), P(136, 262, -0.06)],
                 lambda v: 0.17 - 0.05 * v, 0.045, 5, clear=0.03, tip=0.9, seed=70 + s, reach=0.1, wrap=1.4, thin=0.5, tint=0.5)
        # The swept one.
        fb.tress([P(2, 134, -0.06), P(40, 142, -0.045), P(84, 170, -0.035), P(116, 211, -0.01), H(450 + s * 142, 250, 0.15),
                  H(450 + s * 170, 252, 0.13)],
                 lambda v: 0.11 + 0.055 * math.sin(math.pi * min(1.0, 1.2 * v)), 0.05, 5, clear=0.03, tip=0.8, seed=74 + s,
                 reach=0.05, end=0.55, thin=0.08, wrap=1.2, tint=0.6)
        # The short one over the brow.
        fb.tress([P(1, 146, -0.06), P(24, 152, -0.05), P(45, 178, -0.04), P(48, 212, -0.035), P(31, 243, -0.045)],
                 0.075, 0.042, 3, clear=0.03, tip=0.8, seed=78 + s, reach=0.05, end=0.45, thin=0.08, wrap=1.0, tint=0.5)
        # The wisp along her cheek.
        fb.tress([P(100, 235, -0.05), H(450 + s * 119, 290, 0.14), H(450 + s * 115, 325, 0.17), H(450 + s * 92, 352, 0.21)],
                 0.07, 0.035, 2, clear=0.03, tip=0.6, seed=82 + s, up=out, reach=0.05, end=0.4, thin=0.1, bones=hang, wrap=0.8, tint=0.5)
        # Down over the shoulder.
        def over(dx, ry, z, s=s):
            p = B(450 + s * dx, ry)
            p.z = z
            return p
        fb.tress([P(112, 215, -0.08), H(450 + s * 134, 285, 0.08), H(450 + s * 130, 345, 0.12), over(116, 405, 0.18),
                  over(100, 455, 0.215), over(108, 508, 0.22)],
                 lambda v: 0.13 + 0.03 * math.sin(math.pi * v), 0.055, 5, clear=0.03, tip=0.45, seed=86 + s, up=out, reach=0.14, end=0.62,
                 thin=0.2, bones=hang, wrap=0.8, n_al=44, tint=0.45)
        # And one outside it, falling behind the shoulder.
        fb.tress([P(122, 200, -0.16), H(450 + s * 132, 280, -0.02), H(450 + s * 147, 345, -0.05), over(180, 410, -0.09),
                  over(212, 465, -0.12), over(234, 505, -0.13)],
                 lambda v: 0.15 + 0.02 * v, 0.06, 4, clear=0.03, tip=0.45, seed=90 + s, up=out, reach=0.16, end=0.55,
                 thin=0.2, bones=hang, wrap=0.8, n_al=40, tint=0.45)


def parted(phi):
    """The hairline: high over the brow, down past the temples."""
    return 50.0 - 42.0 * smoothstep(30, 95, abs(phi))


def under():
    """What shows between the locks: a cap of hair under them."""
    first = len(fb.verts)
    fb.scalp(low=parted, grooves=22, tuck_all=True)
    c = fb.SHELL_C
    for i in range(first, len(fb.verts)):
        v = fb.verts[i]
        fb.verts[i] = (fb.off_head(v[0] - (v[0] - c).normalized() * 0.035, 0.012),) + v[1:]
        fb.GROOVES[i] = max(fb.GROOVES.get(i, 0.0), 0.35)


def hair_loose():
    """披髮: let down, as the 三視圖 has it."""
    swept()
    fb.mane()
    under()


def twin_hairline(phi):
    """綁雙馬尾's, seen behind her ears between the bunches: down to the
    nape sooner than figure_blend.py's."""
    a = abs(phi)
    return fb.hairline(phi) if a < 80 else lerp(fb.hairline(80), -42.0, smoothstep(80, 125, a))


def hair_princess():
    """公主頭: its ends, let down longer than the others', no lower than
    her tails hide."""
    low = fb.tail_hide
    fb.tail_hide = lambda: low() + 0.12
    try:
        princess()
    finally:
        fb.tail_hide = low


# ---- her ears and tails -----------------------------------------------------------
fb.EAR_W = 0.185
fb.EAR_ROOT, fb.EAR_TIP = (0.262, 0.235, -0.07), (0.45, 0.765, -0.075)
fb.TAIL_ROOT_PY = 522
fb.TAIL_ROOT_FULL = 0.13
# (her plumes' roots are slim here: the hair ends higher to be hidden)
fb.tail_hide = lambda: fb.tail_root().y + 0.33
TAIL_K = Vector((0.56, 0.56, 0.72))


def tail_line(i):
    root = fb.tail_root()
    at = gen_tails.SHEET_ROOT
    lines = []
    side, pair = (0, 4) if i == 4 else (-1, i) if i < 4 else (1, 8 - i)
    places = gen_tails.SHEET_MIDDLE if i == 4 else gen_tails.SHEET[pair]
    for k, (x, y, z) in enumerate(places):
        off = 0.04 * math.sin(i * 2.3) * k / 4
        p = [(side or 1) * x - at[0], y + off - at[1], z - at[2]]
        lines.append([r + c * q for r, c, q in zip(root, p, TAIL_K)])
    return gen_tails.drawn([list(root)] + lines, fb.TAIL_STEPS)


def tail_radius(s):
    r = 0.6 * gen_tails.sheet_radius(s)
    return max(r, fb.TAIL_ROOT_FULL * (1.0 - s)) if s < 0.3 else r


def leg_round(t):
    """A child's leg: straight to the calf, the ankle slimmer."""
    return 0.1 - 0.008 * math.sin(math.pi * min(1.0, t / 0.6)) - 0.024 * smoothstep(0.62, 1.0, t)


# ---- as figure_blend.py makes her, with these --------------------------------------
for name in ("leg_round", "robe", "borders", "sleeve_at", "cuff", "sash", "tail_line", "tail_radius"):
    setattr(fb, name, globals()[name])
fb.fringe_and_locks = swept
fb.twin_hairline = twin_hairline
princess = fb.HAIRDOS["princess"]
fb.HAIRDOS["princess"] = hair_princess
fb.HAIRDOS = {**{"loose": hair_loose}, **{k: v for k, v in fb.HAIRDOS.items() if k != "loose"}}
fb.ARMBANDS = False
# Her long legs take the steps a pet's pace asks for swung less far; her
# tails right behind her, as drawn from the side.
fb.GAIT = {"swing": 15.5, "tails_back": 0.36}
fb.EYE = "eye: (at: (0.5, -0.13), r: (0.26, 0.225)"
fb.FACE = """        // Her smile and fuller eyes, as the 三視圖 has them.
        almond: true,
        brows: Some((at: (0.5, 0.17), r: (0.14, 0.022), color: "hairtip")),
"""
# Her white cloth and hair shade cool, as drawn.
fb.TOP = '    shadow: Some("#C6BFD0"),\n'
fb.BLUSH = "blush: (at: (0.52, -0.43), r: (0.15, 0.085)"

if __name__ == "__main__":
    fb.main()
