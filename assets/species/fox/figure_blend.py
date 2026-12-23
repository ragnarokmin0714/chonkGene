# The fox's human form as a whole figure made in Blender (Roger,
# 2026-11-17: 「明天用這份檔案使用 blender 進行開發看看」, after his sheet
# inbox/Gemini_Generated_Image_九尾人型(小)-3D示意與局部拆解圖.jpeg). Run
# headless:
#
#   blender -b --factory-startup -P figure_blend.py -- <out dir>
#
# It writes two files into <out dir>:
#
# - figure.mesh: everything but the head, as text for
#   `chonkgene_render::mesh::import` (bare legs, feet and hands, the robe
#   with its borders, the sleeves, the sash with its rope bow, bell and
#   tassels, the ears), each vertex with its bones and touch zone;
# - armbands.mesh: 紅髮版's rope rings round the upper sleeves, for the
#   coats that wear them (the 銀白版 has none);
# - human_figure.ron: human.ron's coats, hair colours and face, with this
#   figure's skeleton and only the painted head (the face is painted on an
#   ellipsoid by our own shaders, so the head stays a baked part), and the
#   meshes it is drawn with, by look.
#
# build_figure.sh runs this and packs what the app embeds into figure/.
#
# Proportions are measured off the sheet's front and side views (her
# outline traced in pixels below, in the sheet's 正面 / 側面 at 2752 px
# wide, cropped at (28, 234)): crown of the hair at y 62, chin 300, sole
# 735, her middle at x 245 in front and 635 from the side. One pixel is K
# model units; the sole lands on FLOOR.
#
# Coordinates are the model's: x to her left, y up, z forward.
import math
import os
import re
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_tails  # noqa: E402  (the beast form's plumes, shared)

K = 0.0034
FLOOR = -1.1
SOLE_PX = 735


def Y(py):
    return FLOOR + (SOLE_PX - py) * K


def X(px):
    """Front view: pixels right of her middle are to her left."""
    return (px - 245) * K


def Z(px):
    """Side view (she faces left): pixels left of her middle are forward."""
    return (635 - px) * K


def smoothstep(a, b, x):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def lerp(a, b, t):
    return a + (b - a) * t


# ---- the skeleton -----------------------------------------------------------
HEAD_C = Vector((0.0, Y(212), -0.02))
HEAD_R = Vector((0.34, 0.33, 0.28))
# Her lower face, a part of its own on the painted head: the sheet's side
# view has the cheeks, mouth and chin well forward of the brow (a baby's
# face, fullest low down), the chin's underside at y 0.35.
JAW_C = Vector((0.0, 0.46, 0.10))
JAW_R = Vector((0.24, 0.13, 0.178))
NECK_Y = Y(318)
SHOULDER = Vector((X(305), Y(345), -0.04))  # her left shoulder joint
CUFF = Vector((-X(95), Y(468), -0.095))  # the middle of her left cuff
# Her elbow, half way down the sleeve: the forearm bends there, the hand and
# the sleeve's open end with it (Roger, 2026-11-24, her moves 「生疏」:
# straight arms stuck out could do no more than swing).
ELBOW = SHOULDER.lerp(CUFF, 0.5)
HIP = Vector((X(290), Y(560), 0.0))
ANKLE_Y = Y(705)
SASH_TOP, SASH_BOT = Y(437), Y(489)
HEM_Y = Y(615)

PIVOTS = {
    "body": Vector((0, Y(560), 0)),
    "hips": Vector((0, Y(540), 0)),
    "head": Vector((0, NECK_Y, 0)),
    "arm_l": SHOULDER,
    "arm_r": Vector((-SHOULDER.x, SHOULDER.y, SHOULDER.z)),
    "fore_l": ELBOW,
    "fore_r": Vector((-ELBOW.x, ELBOW.y, ELBOW.z)),
    "leg_l": HIP,
    "leg_r": Vector((-HIP.x, HIP.y, HIP.z)),
    "bell": Vector((0, Y(470), 0.2)),
    "ear_l": Vector((0.25, HEAD_C.y + 0.26, -0.06)),
    "ear_r": Vector((-0.25, HEAD_C.y + 0.26, -0.06)),
    "hair_b": Vector((0, HEAD_C.y + 0.3, -0.2)),
    "hair_l": Vector((0.28, HEAD_C.y + 0.1, 0.0)),
    "hair_r": Vector((-0.28, HEAD_C.y + 0.1, 0.0)),
}
PARENTS = {
    "hips": "body", "head": "body", "arm_l": "body", "arm_r": "body", "bell": "body",
    "fore_l": "arm_l", "fore_r": "arm_r",
    "ear_l": "head", "ear_r": "head", "hair_b": "head", "hair_l": "head", "hair_r": "head",
}

# ---- her proportions -----------------------------------------------------------
# The sheet's figure is slim, the head a third of her; beside the other pets
# (round, the head as big as the rest of them) she looked another kind of
# thing (Roger, 2026-11-24: 「九尾的人型與其他寵物比例差太多」). Everything
# is made as measured off the sheet, then reshaped as it is written: the
# head, with the ears and the hair on it, grown about the neck; the body
# below wider and deeper; the legs and the body shorter, the feet kept; the
# arms a little bigger about the shoulder, at the same slant; the tails
# moved with their root, their size kept: about two heads tall, as the
# other pets are. FIGURE_SHAPE="<head> <wide> <legs> <body> <arms>" in the
# environment tries other proportions ("1 1 1 1 1": the sheet's).
SHAPE = dict(head=1.45, wide=1.28, legs=0.65, body=0.88, arms=1.12)
if os.environ.get("FIGURE_SHAPE"):
    SHAPE = dict(zip(SHAPE, map(float, os.environ["FIGURE_SHAPE"].split())))
HEAD_BONES = {"head", "ear_l", "ear_r", "hair_b", "hair_l", "hair_r"}
ARM_BONES = {"arm_l": 1.0, "fore_l": 1.0, "arm_r": -1.0, "fore_r": -1.0}  # and their side
NECK = Vector((0.0, NECK_Y, 0.0))


def squeeze(y):
    """How much the body is shortened at height `y`: the feet kept, the
    legs by SHAPE legs, from the hips up by SHAPE body."""
    s = lerp(1.0, SHAPE["legs"], smoothstep(ANKLE_Y, ANKLE_Y + 0.1, y))
    return lerp(s, SHAPE["body"], smoothstep(HIP.y - 0.05, HIP.y + 0.15, y))


SQUEEZE_STEP = 0.001
SQUEEZED = [0.0]  # how high above the floor each step's height ends up
for _k in range(4000):
    _y = FLOOR + (_k + 0.5) * SQUEEZE_STEP
    SQUEEZED.append(SQUEEZED[-1] + squeeze(_y) * SQUEEZE_STEP)


def body_y(y):
    f = (y - FLOOR) / SQUEEZE_STEP
    if f <= 0:
        return y
    k = min(int(f), len(SQUEEZED) - 2)
    return FLOOR + SQUEEZED[k] + (f - k) * (SQUEEZED[k + 1] - SQUEEZED[k])


def body_at(p):
    return Vector((p.x * SHAPE["wide"], body_y(p.y), p.z * SHAPE["wide"]))


def head_at(p):
    return body_at(NECK) + (p - NECK) * SHAPE["head"]


def arm_at(p, side):
    shoulder = Vector((side * SHOULDER.x, SHOULDER.y, SHOULDER.z))
    return body_at(shoulder) + (p - shoulder) * SHAPE["arms"]


def tail_at(p):
    root = tail_root()
    return body_at(root) + (p - root)


def reshape(p, bones, zone):
    """Where a vertex made as measured ends up. Hair hanging below the neck
    goes over to the body's reshaping as it falls, so its ends stay where
    they hang (at the sash, over the shoulders) as the head grows."""
    if zone == "tail":
        return tail_at(p)
    total = sum(w for _, w in bones) or 1.0
    on_arm = sum(w for name, w in bones if name in ARM_BONES) / total
    if on_arm > 0.0:
        side = next(ARM_BONES[name] for name, _ in bones if name in ARM_BONES)
        return body_at(p).lerp(arm_at(p, side), on_arm)
    on_head = sum(w for name, w in bones if name in HEAD_BONES) / total
    on_head *= 1.0 - smoothstep(NECK_Y - 0.02, NECK_Y - 0.3, p.y)
    return body_at(p).lerp(head_at(p), on_head)


def reshape_pivot(name, p):
    if name.startswith("tail"):
        return tail_at(p)
    if name in ARM_BONES:
        return arm_at(p, ARM_BONES[name])
    return head_at(p) if name in HEAD_BONES else body_at(p)

# ---- what is written ----------------------------------------------------------
# A vertex: position, colour slots a and b mixed t, shine, fuzz, bones,
# touch zone.
verts = []
faces = []


def vert(p, a, b="", t=0.0, gloss=0.15, fuzz=0.0, bones=(("body", 1.0),), zone="back"):
    verts.append((Vector(p), a, b or a, t, gloss, fuzz, tuple(bones), zone))
    return len(verts) - 1


def face_out(first):
    """Turn the triangles from `first` on outward if they face in (by their
    signed volume: a closed part's does not depend on where it is), and
    mark them done, so the piece they are in leaves them be."""
    vol = sum(verts[a][0].dot(verts[b][0].cross(verts[c][0])) for a, b, c in faces[first:])
    if vol < 0:
        faces[first:] = [(a, c, b) for a, b, c in faces[first:]]
    ORIENTED.update(range(first, len(faces)))


ORIENTED = set()


def grid(rows, close_around, color, close_top=None, close_bottom=None):
    """Triangles over `rows` (lists of vertex indices, same length each);
    around each row closed if `close_around`. Optional caps: a vertex
    index fanned to the first or last row."""
    n = len(rows[0])
    m = n if close_around else n - 1
    for r in range(len(rows) - 1):
        a, b = rows[r], rows[r + 1]
        for j in range(m):
            j2 = (j + 1) % n
            faces.append((a[j], b[j], b[j2]))
            faces.append((a[j], b[j2], a[j2]))
    for cap, row, flip in ((close_top, rows[0], True), (close_bottom, rows[-1], False)):
        if cap is None:
            continue
        for j in range(m):
            j2 = (j + 1) % n
            faces.append((cap, row[j2], row[j]) if flip else (cap, row[j], row[j2]))


# ---- the skin: legs, feet, hands, neck --------------------------------------
# Metaballs, so each part is one smooth surface. Each part is a family of
# its own (Blender joins metaballs only by name), at its own resolution:
# the fingers and toes need a fine one, the legs do not.
#
# A metaball's field is stiffness × (1 − d²/R²)³, shown where it reaches
# the threshold, so a lone ball shows at R·√(1 − (threshold/stiffness)^⅓)
# (0.575 R at stiffness 2: measured the same). A stiff ball's field falls
# away fast outside what shows: stiff fingers and toes side by side keep
# the grooves between them (at stiffness 8 two touching ones bridge only
# 6 % past their own size; at 2, 19 %).
THRESHOLD = 0.6


def seen(stiff):
    return math.sqrt(1 - (THRESHOLD / stiff) ** (1 / 3))


class Balls:
    def __init__(self, name, res):
        self.mb = bpy.data.metaballs.new(name)
        self.mb.resolution = res
        self.mb.render_resolution = res
        self.mb.threshold = THRESHOLD
        self.obj = bpy.data.objects.new(name, self.mb)
        bpy.context.scene.collection.objects.link(self.obj)

    def ball(self, at, r, kind="BALL", size=(1, 1, 1), rot=None, stiff=2.0):
        """A ball showing `r` round (a capsule's size_x is its half length
        in units, unscaled; an ellipsoid's sizes scale `r`; a cube shows
        as a box `size` from its middle each way plus `r`, rounded `r`)."""
        e = self.mb.elements.new()
        e.type = kind
        e.co = at
        e.radius = r / seen(stiff)
        e.stiffness = stiff
        if kind in ("ELLIPSOID", "CAPSULE", "CUBE"):
            e.size_x, e.size_y, e.size_z = size
        if rot is not None:
            e.rotation = rot

    def capsule(self, a, b, r, stiff=2.0):
        """A capsule from a to b, `r` round."""
        d = b - a
        self.ball((a + b) / 2, r, "CAPSULE", (d.length / 2, 1, 1),
                  Vector((1, 0, 0)).rotation_difference(d.normalized()), stiff)

    def oriented(self, at, r, size, frame, stiff=2.0):
        """An ellipsoid with its axes along `frame` (three vectors)."""
        from mathutils import Matrix
        m = Matrix((frame[0], frame[1], frame[2])).transposed()
        self.ball(at, r, "ELLIPSOID", size, m.to_quaternion(), stiff)

    def mesh(self, bones, zone, gloss=0.05, keep=None):
        """Into the figure; `keep` thins it to that share of its triangles
        (Blender's Decimate: the fine resolution the toes and fingers need
        would be wasted on the rest)."""
        dg = bpy.context.evaluated_depsgraph_get()
        me = self.obj.evaluated_get(dg).to_mesh()
        if keep is not None:
            solid = bpy.data.meshes.new_from_object(self.obj.evaluated_get(dg))
            thin = bpy.data.objects.new(self.obj.name + "_thin", solid)
            bpy.context.scene.collection.objects.link(thin)
            mod = thin.modifiers.new("thin", "DECIMATE")
            mod.ratio = keep
            dg = bpy.context.evaluated_depsgraph_get()
            me = thin.evaluated_get(dg).to_mesh()
        idx = [vert(v.co.copy(), "skin", gloss=gloss, bones=bones(v.co), zone=zone) for v in me.vertices]
        for poly in me.polygons:
            vs = [idx[i] for i in poly.vertices]
            for k in range(1, len(vs) - 1):
                faces.append((vs[0], vs[k], vs[k + 1]))


def leg_round(t):
    """How round a leg is at `t`, 0 the hip … 1 the ankle."""
    return 0.088 + 0.006 * math.sin(math.pi * min(1.0, t / 0.75))


def legs():
    """The legs and the feet as one surface: a close chain of balls down
    each leg (a full thigh, a round calf, an ankle hardly narrower), plump
    feet as wide as the legs (the sheet's front view), and along the front
    of each a row of five toes flush with it, the big toe on the inside,
    the grooves between them showing (stiff toes keep them); the toes reach
    a little past the shin (its side view)."""
    b = Balls("legs", 0.0045)
    for s in (1, -1):
        x = s * HIP.x
        top, ankle = HIP.y - 0.02, FLOOR + 0.075
        steps = 22
        for i in range(steps + 1):
            t = i / steps
            r = leg_round(t)
            # Front to back (the sheet's side view): as deep as wide at the
            # top, the calf bulging behind, the ankle slimmer; the leg's
            # middle 0.04 to 0.06 behind hers.
            deep = 1.0 - 0.22 * smoothstep(0.35, 1.0, t)
            z = -0.035 - 0.025 * smoothstep(0.0, 0.5, t)
            b.ball(Vector((x, lerp(top, ankle, t), z)), r, "ELLIPSOID", (1.0, 1.0, deep))
        # The foot is hardly more than the leg's end (the sheet's side view:
        # the toes a little past the shin, no heel behind the calf): a flat
        # sole as wide as the leg, and along its front, low, a row of five
        # toes taller than they are wide, the big toe on the inside, the
        # grooves between them showing.
        fx = x * 1.02
        # A rounded box, so the front is flat across like the sheet's and
        # all five toes show along it.
        b.ball(Vector((fx, FLOOR + 0.04, -0.022)), 0.03, "CUBE", (0.058, 0.008, 0.095))
        for dx, r, sx in ((-0.066, 0.027, 0.72), (-0.032, 0.025, 0.7), (0.0, 0.0245, 0.7),
                          (0.031, 0.0235, 0.7), (0.061, 0.022, 0.72)):
            b.ball(Vector((fx + s * dx, FLOOR + 0.025, 0.104 - 0.15 * abs(dx + 0.01) ** 1.5)),
                   r, "ELLIPSOID", (sx, 1.0, 0.82), stiff=6.0)

    def bones(p):
        side = "l" if p.x > 0 else "r"
        w = smoothstep(HIP.y - 0.12, HIP.y + 0.02, p.y)
        return ((f"leg_{side}", 1 - w), ("hips", w))
    b.mesh(bones, "paw", keep=0.3)


def hands():
    """Chubby little hands out of the cuffs, as the sheet draws them, the
    fingers short and round, nearly a mitten: from the side the back of the hand, four fingers side by side front to back
    with the thumb in front; from the front its edge. They point out and
    down at 45°, the palm turned to the body."""
    b = Balls("hands", 0.0045)
    axis = (CUFF - SHOULDER).normalized()
    for s in (1, -1):
        ax = Vector((s * axis.x, axis.y, axis.z))
        cuff = Vector((s * CUFF.x, CUFF.y, CUFF.z))
        hd = Vector((s * math.cos(math.radians(45)), -math.sin(math.radians(45)), 0.0))
        z = Vector((0, 0, 1))
        w = z
        n = hd.cross(w)
        if n.x * s > 0:  # the palm faces the body
            w = -z
            n = hd.cross(w)
        # The wrist at the cuff's opening (its underside reaches further),
        # the whole hand out of it, 0.23 to the fingertips.
        wrist = cuff + ax * 0.07
        b.capsule(cuff - ax * 0.05, wrist, 0.045)
        b.oriented(wrist + hd * 0.08 + n * 0.004, 0.075, (1.1, 1.15, 0.62), (hd, w, n))
        for k, (off, ln) in enumerate(((-0.064, 0.022), (-0.022, 0.034), (0.022, 0.035), (0.064, 0.024))):
            base = wrist + hd * 0.14 + z * off
            tip = base + (hd + n * 0.18).normalized() * ln
            b.capsule(base, tip, 0.03, stiff=6.0)
        tb = wrist + hd * 0.07 + z * 0.088 + n * 0.03
        b.capsule(tb, tb + (hd * 0.6 + z * 0.5 + n * 0.4).normalized() * 0.045, 0.029, stiff=5.0)
    b.mesh(lambda p: ((f"fore_{'l' if p.x > 0 else 'r'}", 1.0),), "paw", keep=0.4)


def neck():
    b = Balls("neck", 0.0085)
    b.capsule(Vector((0, NECK_Y - 0.005, -0.03)), Vector((0, NECK_Y + 0.065, -0.03)), 0.075)

    def bones(p):
        w = smoothstep(NECK_Y - 0.06, NECK_Y + 0.06, p.y)
        return (("head", w), ("body", 1 - w))
    b.mesh(bones, "chin")


# ---- the robe -------------------------------------------------------------------
# Her outline, (y px, half width px in front, forward px and back px from
# the side), neck to hem.
ROBE = [
    (316, 30, 16, 26),
    (326, 48, 22, 34),
    (338, 62, 28, 40),
    (360, 66, 41, 44),
    (400, 67, 60, 45),
    (440, 69, 62, 46),
    (485, 72, 61, 52),
    (520, 84, 70, 79),
    (560, 100, 80, 88),
    (595, 113, 86, 98),
    (614, 119, 89, 103),
    # (the back hangs lower than the front: past the hem's front)
    (660, 133, 99, 120),
]
ROBE_AROUND = 168
FOLDS = 9
HEM_FRONT, HEM_BACK = 614, 625


def hem(th):
    """Where the hem is at turn th: the back hangs longer than the front
    (the sheet's side view)."""
    return HEM_FRONT + (HEM_BACK - HEM_FRONT) * (1 - math.cos(th)) / 2


def robe_at(py):
    """Half width, forward and back reach (model units) at sheet height py."""
    for (y0, *a), (y1, *b) in zip(ROBE, ROBE[1:]):
        if y0 <= py <= y1:
            t = (py - y0) / (y1 - y0)
            t = t * t * (3 - 2 * t) * 0.5 + t * 0.5
            return [lerp(u, v, t) * K for u, v in zip(a, b)]
    return [c * K for c in (ROBE[0][1:] if py < ROBE[0][0] else ROBE[-1][1:])]


def fold(py, th):
    """Soft folds falling from the sash, deeper toward the hem; a few
    creases over the chest."""
    k = smoothstep(492, 612, py)
    f = k * (0.010 * math.sin(FOLDS * th + 0.6) + 0.004 * math.sin(23 * th + 1.3))
    chest = smoothstep(340, 380, py) * (1 - smoothstep(420, 437, py))
    return f + chest * 0.002 * math.sin(14 * th + 0.4)


def section(py, th, out=0.0):
    """On the robe at height py, turned th (0 facing you, + to her left),
    `out` off the cloth."""
    a, f, b = robe_at(py)
    c, s = math.cos(th), math.sin(th)
    # Round, a little fuller at the sides than an ellipse (the sheet's
    # cloth curves all the way round: its hem and sash show as arcs).
    e = 2.15
    sx = math.copysign(abs(s) ** (2 / e), s)
    cz = math.copysign(abs(c) ** (2 / e), c)
    depth = f if c > 0 else b
    o = out + fold(py, th)
    return Vector(((a + o) * sx, Y(py), (depth + o) * cz))


def robe_normal(py, th):
    dpy = section(py + 0.5, th) - section(py - 0.5, th)
    dth = section(py, th + 0.003) - section(py, th - 0.003)
    return dpy.cross(dth).normalized()


def front_at(x, y):
    """(py, th) of the point on the robe's front at x, model height y."""
    py = SOLE_PX - (y - FLOOR) / K
    lo, hi = -1.5, 1.5
    for _ in range(40):
        mid = (lo + hi) / 2
        if section(py, mid).x < x:
            lo = mid
        else:
            hi = mid
    return py, (lo + hi) / 2


def catmull(pts, per=12):
    """A smooth curve through 2D points."""
    out = []
    ext = [pts[0]] + pts + [pts[-1]]
    for i in range(1, len(ext) - 2):
        p0, p1, p2, p3 = ext[i - 1], ext[i], ext[i + 1], ext[i + 2]
        for k in range(per):
            t = k / per
            out.append(tuple(
                0.5 * (2 * p1[j] + (-p0[j] + p2[j]) * t + (2 * p0[j] - 5 * p1[j] + 4 * p2[j] - p3[j]) * t * t
                       + (-p0[j] + 3 * p1[j] - 3 * p2[j] + p3[j]) * t ** 3) for j in range(2)))
    out.append(pts[-1])
    return out


# The crossed collar (her right panel over her left, as in the sheet): the
# overlap's edge up from the hem on her right, under the sash, across her
# chest to beside her neck on her left, round the back of the neck, and
# down the inner panel on her right into the V.
SKIRT_EDGE = [(-0.175, Y(606)), (-0.165, Y(560)), (-0.15, Y(500)), (-0.13, Y(455))]
OUTER_LAPEL = [(-0.11, Y(430)), (-0.05, Y(400)), (0.015, Y(362)), (0.058, Y(326))]
INNER_LAPEL = [(-0.058, Y(326)), (-0.03, Y(350)), (0.0, Y(372))]
# High round the neck, so no cloth shows above the collar.
NECK_PY = 321
BAND = 0.066
# The hem's border runs down to the hem itself, as drawn (its middle this
# far above the hem).
HEM_UP, HEM_W = 17.0, 0.12


def robe_bones(p):
    w = smoothstep(SASH_BOT, SASH_BOT - 0.2, p.y)
    bones = [("body", 1 - w), ("hips", w)] if w > 0 else [("body", 1.0)]
    side = "l" if p.x > 0 else "r"
    arm = 0.6 * smoothstep(0.17, 0.25, abs(p.x)) * smoothstep(Y(380), Y(340), p.y)
    if arm > 0:
        bones = [(n, w * (1 - arm)) for n, w in bones] + [(f"arm_{side}", arm)]
    return bones


def robe():
    rows = []
    py_rows = []
    y = ROBE[0][0]
    while y < HEM_FRONT:
        py_rows.append(y)
        y += 2.0 if y > 560 else 3.0
    py_rows.append(HEM_FRONT)
    top_py = ROBE[0][0]
    for py in py_rows:
        row = []
        for j in range(ROBE_AROUND):
            th = 2 * math.pi * j / ROBE_AROUND
            # The rows stretch down to wherever the hem is at this turn.
            at = top_py + (py - top_py) * (hem(th) - top_py) / (HEM_FRONT - top_py)
            p = section(at, th)
            row.append(vert(p, "robe", gloss=0.08, fuzz=0.25, bones=robe_bones(p)))
        rows.append(row)
    # Closed round the neck; the hem turns in, the cloth's thickness.
    top = vert(Vector((0, Y(ROBE[0][0]) + 0.005, -0.01)), "robe", bones=[("body", 1.0)])
    lip, inner = [], []
    for j in range(ROBE_AROUND):
        th = 2 * math.pi * j / ROBE_AROUND
        p = section(hem(th) + 1.5, th, out=-0.012)
        lip.append(vert(p, "gold", gloss=0.4, bones=robe_bones(p)))
        p = section(hem(th) - 8, th, out=-0.03)
        inner.append(vert(p, "robe", bones=robe_bones(p)))
    grid(rows + [lip, inner], True, "robe", close_top=top)


# ---- borders: woven bands laid over the cloth ---------------------------------
# A woven border's vertex: where it is on its band, in half-widths (`x`
# along, `y` across), the band's half width, and the pattern's colour slot.
# Written as `w` lines; mesh.wgsl `woven` draws the pattern from them.
WOVEN = {}
WEAVE = 2.6  # the scroll's period, in half-widths (mesh.wgsl `woven`)
BANDED = []


def band(path_pts, normals, width, bones_fn, closed=False, a="trim", b="gold", lift=0.006,
         across=25, zone="back", on=None):
    """A border strip `width` wide along a line of points on a surface
    (with the surface's normals there): a raised gold cord along each edge,
    standing `lift` proud of the cloth with its edges tucked down into it;
    the scroll in its middle is woven by the shader. `on(i, down, out)`: the
    cloth `down` from the line's point `i` (a fraction between two of them)
    and `out` off it, for a band that follows the cloth's curve across it
    too (flat across, folds came through it)."""
    half = width / 2
    step = 0.004
    cum = [0.0]
    for p, q in zip(path_pts, path_pts[1:]):
        cum.append(cum[-1] + (q - p).length)
    total = cum[-1]
    n = max(2, int(total / step))
    # A closed band holds a whole number of the pattern, so it meets itself.
    stretch = 1.0
    if closed:
        reps = max(1, round(total / half / WEAVE))
        stretch = reps * WEAVE * half / total
    rows = []
    j = 0
    for i in range(n + 1):
        u = total * i / n
        while j < len(cum) - 2 and cum[j + 1] < u:
            j += 1
        t = (u - cum[j]) / max(cum[j + 1] - cum[j], 1e-9)
        p = path_pts[j].lerp(path_pts[j + 1], t)
        nm = normals[j].lerp(normals[j + 1], t).normalized()
        tan = (path_pts[j + 1] - path_pts[j]).normalized()
        acr = nm.cross(tan).normalized()
        row = []
        for k in range(across):
            v = -1 + 2 * k / (across - 1)
            av = abs(v)
            # The cord: a half-round along each edge.
            cord = math.sqrt(max(0.0, 1 - ((av - 0.9) / 0.1) ** 2))
            h = lift * (1 - smoothstep(0.96, 1.0, av)) + 0.0045 * cord \
                - 0.003 * smoothstep(0.97, 1.0, av)
            q = on(j + t, -math.copysign(v * half, acr.y * v), h) if on else p + acr * (v * half) + nm * h
            row.append(vert(q, a, gloss=0.35, fuzz=0.02, bones=bones_fn(q), zone=zone))
            WOVEN[row[-1]] = (u * stretch / half, v, half, b)
        rows.append(row)
    first = len(faces)
    grid(rows, False, a)
    # An open strip has no inside to judge by: face it along the cloth's
    # normal.
    fa, fb, fc = faces[first]
    if (verts[fb][0] - verts[fa][0]).cross(verts[fc][0] - verts[fa][0]).dot(normals[0]) < 0:
        faces[first:] = [(x, z, y) for x, y, z in faces[first:]]
    BANDED.extend(range(first, len(faces)))


def borders():
    # The hem's border all round.
    ths = [2 * math.pi * j / 720 for j in range(721)]
    path = [section(hem(th) - HEM_UP, th) for th in ths]
    nrm = [robe_normal(hem(th) - HEM_UP, th) for th in ths]
    def on(i, down, out):
        th = 2 * math.pi * i / 720
        return section(hem(th) - HEM_UP + down / K, th, out)
    band(path, nrm, HEM_W, robe_bones, closed=True, on=on)
    # The collar: one band from the hem up the overlap's edge, across her
    # chest, round the back of her neck and down into the V.
    params = [front_at(x, y) for x, y in catmull(SKIRT_EDGE + OUTER_LAPEL, 16)]
    th0 = params[-1][1]
    _, th1 = front_at(*INNER_LAPEL[0])
    ring = []
    for k in range(1, 60):
        t = k / 60
        ring.append((lerp(params[-1][0], NECK_PY, smoothstep(0, 0.15, t)) if t < 0.5 else
                     lerp(NECK_PY, front_at(*INNER_LAPEL[0])[0], smoothstep(0.85, 1, t)),
                     lerp(th0, th1 + 2 * math.pi, t)))
    params += ring + [front_at(x, y) for x, y in catmull(INNER_LAPEL, 16)]
    band([section(py, th) for py, th in params], [robe_normal(py, th) for py, th in params],
         BAND, robe_bones)


# ---- the sleeves: wide trumpet sleeves, a border at the cuff ------------------
def sleeve_frame(s):
    sh = Vector((s * SHOULDER.x * 0.75, SHOULDER.y + 0.01, SHOULDER.z))
    cf = Vector((s * CUFF.x, CUFF.y, CUFF.z))
    axis = (cf - sh).normalized()
    side = Vector((0, 0, 1)).cross(axis).normalized() * (1 if s > 0 else -1)
    fwd = axis.cross(side).normalized()
    if fwd.z < 0:
        fwd = -fwd
    return sh, axis, side, fwd, (cf - sh).length


def sleeve_at(s, t, a, out=0.0, ext=0.0):
    """On sleeve s at t (0 shoulder … 1 cuff) and turn a (0 along the top
    of the arm)."""
    sh, axis, side, fwd, length = sleeve_frame(s)
    tt = min(t, 1.0)
    # A soft bell: it swells a little on the way out, then opens wide.
    r = 0.085 + 0.088 * tt ** 1.4 + 0.012 * math.sin(math.pi * tt) + out
    # Folds round the sleeve, deeper toward the cuff.
    r += 0.006 * t * math.sin(7 * a + 0.8)
    u, v = math.cos(a), math.sin(a)
    # The cloth hangs: fuller underneath, and its underside reaches further
    # out than its top, so the opening tips down (the sheet's cuffs).
    under = max(0.0, -u)
    hang = 0.06 * tt * tt * under
    reach = 0.045 * tt ** 3 * under
    d = side * (u * r * (1.0 + 0.25 * under)) + fwd * (v * r * 0.92)
    return sh + axis * (length * t + ext + reach) + d - Vector((0, hang, 0))


def sleeve_normal(s, t, a):
    dt = sleeve_at(s, t + 0.003, a) - sleeve_at(s, t - 0.003, a)
    da = sleeve_at(s, t, a + 0.003) - sleeve_at(s, t, a - 0.003)
    n = da.cross(dt).normalized()
    c = sleeve_at(s, t, a) - sleeve_at(s, t, a, out=-0.05)
    return n if n.dot(c) > 0 else -n


def sleeve_bones(s, t):
    """The sleeve's bones at t (0 shoulder … 1 cuff): the body's at the
    shoulder, the upper arm's, the forearm's past the elbow (half way)."""
    side = "l" if s > 0 else "r"
    w = smoothstep(0.0, 0.3, t)
    f = smoothstep(0.38, 0.62, t)
    return tuple((name, k) for name, k in (("body", 1 - w), (f"arm_{side}", w * (1 - f)),
                                           (f"fore_{side}", w * f)) if k > 0)


def sleeve(s):
    n_al, n_ar = 40, 72
    rows = []
    for i in range(n_al + 1):
        t = i / n_al
        rows.append([vert(sleeve_at(s, t, 2 * math.pi * j / n_ar), "robe", gloss=0.08, fuzz=0.25,
                          bones=sleeve_bones(s, t)) for j in range(n_ar)])
    # The cuff's edge turned in, so it has a thickness.
    for color, out, ext in (("gold", -0.012, 0.008), ("robe", -0.022, -0.03)):
        rows.append([vert(sleeve_at(s, 1.0, 2 * math.pi * j / n_ar, out, ext), color,
                          bones=sleeve_bones(s, 1.0)) for j in range(n_ar)])
    grid(rows, True, "robe")


def cuff(s):
    bone = f"fore_{'l' if s > 0 else 'r'}"
    t = 0.905
    path = [sleeve_at(s, t, 2 * math.pi * j / 400) for j in range(401)]
    nrm = [sleeve_normal(s, t, 2 * math.pi * j / 400) for j in range(401)]
    band(path, nrm, 0.085, lambda q: ((bone, 1.0),), closed=True)


def armband(s):
    """Up at the shoulder, on 紅髮版's robe only (the 銀白版 has none): a
    fat rope ring in the sash's colour round the sleeve, a gold braid
    beside it. Written to a file of its own (armbands.mesh), for the coats
    that wear it."""
    bone = f"arm_{'l' if s > 0 else 'r'}"
    arm = lambda q: ((bone, 0.8), ("body", 0.2))
    rope([sleeve_at(s, 0.16, 2 * math.pi * j / 72, out=0.016) for j in range(72)], 0.017, "sash",
         arm, closed=True)
    rope([sleeve_at(s, 0.225, 2 * math.pi * j / 72, out=0.01) for j in range(72)], 0.009, "gold",
         arm, closed=True)


# ---- tubes: the sash, the rope, the bow, cords --------------------------------
def tube(path, radius, color, bones, zone="back", closed=False, sides=12, gloss=0.25,
         twist=0.0, b_color=None, caps=True):
    """A round tube along `path` (Vectors), radius(t) or a number."""
    rf = radius if callable(radius) else (lambda t, r=radius: r)
    n = len(path)
    rows = []
    first = len(faces)
    prev_side = None
    for i, p in enumerate(path):
        if closed:
            d = path[(i + 1) % n] - path[i - 1]
        else:
            d = path[min(i + 1, n - 1)] - path[max(i - 1, 0)]
        d.normalize()
        ref = Vector((0, 1, 0)) if abs(d.y) < 0.9 else Vector((1, 0, 0))
        side = d.cross(ref).normalized() if prev_side is None else (prev_side - d * prev_side.dot(d)).normalized()
        prev_side = side
        up = side.cross(d).normalized()
        t = i / (n - (0 if closed else 1))
        r = rf(t)
        row = []
        for j in range(sides):
            a = 2 * math.pi * j / sides + twist * t
            q = p + (side * math.cos(a) + up * math.sin(a)) * r
            row.append(vert(q, color, b_color or color, 0.0, gloss=gloss,
                            bones=bones(q) if callable(bones) else bones, zone=zone))
        rows.append(row)
    if closed:
        rows.append(rows[0])
        grid(rows, True, color)
    else:
        a = vert(path[0] - (path[1] - path[0]).normalized() * rf(0) * 0.5, color,
                 bones=bones(path[0]) if callable(bones) else bones, zone=zone)
        b = vert(path[-1] + (path[-1] - path[-2]).normalized() * rf(1) * 0.5, color,
                 bones=bones(path[-1]) if callable(bones) else bones, zone=zone)
        grid(rows, True, color, close_top=a if caps else None, close_bottom=b if caps else None)
    face_out(first)


def rope(path, r, color, bones, closed=False):
    """Three strands twisted round each other: a braided cord."""
    n = len(path)
    for k in range(3):
        pts = []
        prev = None
        for i, p in enumerate(path):
            d = (path[(i + 1) % n] - path[i - 1]) if closed else \
                (path[min(i + 1, n - 1)] - path[max(i - 1, 0)])
            d.normalize()
            ref = Vector((0, 1, 0)) if abs(d.y) < 0.9 else Vector((1, 0, 0))
            side = d.cross(ref).normalized() if prev is None else (prev - d * prev.dot(d)).normalized()
            prev = side
            up = side.cross(d).normalized()
            arc = sum((path[m] - path[m - 1]).length for m in range(1, i + 1))
            a = arc / (r * 3.2) * 2 * math.pi + k * 2 * math.pi / 3
            pts.append(p + (side * math.cos(a) + up * math.sin(a)) * r * 0.55)
        tube(pts, r * 0.62, color, bones, closed=closed, sides=8, gloss=0.35)


def ring_path(y, out, n=96):
    py = SOLE_PX - (y - FLOOR) / K
    return [section(py, 2 * math.pi * j / n, out=out) for j in range(n)]


def sash():
    body = (("body", 1.0),)
    # The wide sash: a band round her waist over the robe.
    rows = []
    for i in range(9):
        y = lerp(SASH_TOP, SASH_BOT, i / 8)
        edge = min(i, 8 - i)
        out = 0.012 + (0.004 if edge > 0 else 0.0)
        rows.append([vert(p, "sash", gloss=0.12, fuzz=0.2) for p in ring_path(y, out)])
    grid(rows, True, "sash")
    # A gold braided cord round the waist (it shows through the bow's
    # loops); at the front, a fat rope bow in the sash's colour (the
    # sheet's 紅金編織繩: red rope over gold), its knot, its two ends hanging
    # in tassels with gold caps; the bell hung under the knot.
    yr = lerp(SASH_TOP, SASH_BOT, 0.45)
    rope(ring_path(yr, 0.03), 0.014, "gold", body, closed=True)
    front = ring_path(yr, 0.03)[0]
    knot = front + Vector((0, 0.004, 0.04))
    for s in (1, -1):
        loop = []
        for j in range(49):
            a = 2 * math.pi * j / 48
            # Out to the side and back round: a fat teardrop from the knot.
            x = 0.108 * (1 - math.cos(a))
            yy = 0.088 * math.sin(a) * (0.5 + 0.5 * (1 - math.cos(a)) / 2)
            # Round the body's front as it goes out to the side, the loop
            # standing out from the sash in the middle.
            puff = 0.025 * math.sin(a / 2) ** 2
            loop.append(knot + Vector((s * x, yy, puff - 0.065 * ((1 - math.cos(a)) / 2) ** 1.5)))
        rope(loop, 0.028, "sash", body, closed=True)
    # The knot: the rope wound round and round a core, as tied.
    sphere(knot, Vector((0.046, 0.05, 0.036)), "sash", body, gloss=0.25)
    for k, dy in enumerate((-0.03, 0.0, 0.03)):
        ry = math.sqrt(max(0.0, 1 - (dy / 0.058) ** 2))
        rope([knot + Vector((0.05 * ry * math.sin(2 * math.pi * j / 36), dy,
                             0.04 * ry * math.cos(2 * math.pi * j / 36))) for j in range(36)],
             0.0135, "sash", body, closed=True)
    for s in (1, -1):
        a = knot + Vector((s * 0.03, -0.035, 0.0))
        b = a + Vector((s * 0.05, -0.085, -0.004))
        rope([a.lerp(b, i / 10) for i in range(11)], 0.017, "sash", body)
        # The gold cap, then the tassel's threads flaring out below it.
        tube([b + Vector((0, 0.012, 0)), b + Vector((0, -0.022, 0))], 0.024, "gold", body,
             sides=14, gloss=0.5)
        tube([b + Vector((0, -0.018, 0)), b + Vector((s * 0.004, -0.085, 0))],
             lambda t: lerp(0.019, 0.036, t ** 0.8) * (1 - 0.4 * smoothstep(0.85, 1.0, t)), "sash",
             body, sides=18, gloss=0.15)
    # The bell: round, a raised band round its middle, a loop on top, and
    # a slot from a round hole up its lower half; hung close under the knot.
    bc = knot + Vector((0, -0.098, 0.03))
    bell(bc, 0.063)


def bell(c, r, bones=(("bell", 1.0),)):
    sphere(c, Vector((r, r * 0.94, r)), "gold", bones, gloss=0.75, slot=True)
    tube([c + Vector((r * 1.005 * math.sin(2 * math.pi * j / 64), -0.08 * r,
                      r * 1.005 * math.cos(2 * math.pi * j / 64))) for j in range(64)],
         0.11 * r, "gold", bones, closed=True, sides=8, gloss=0.75)
    tube([c + Vector((0, r * 0.94 + 0.28 * r * (1 - math.cos(2 * math.pi * j / 32)) * 0.5
                      + 0.0, 0.0)) + Vector((0.3 * r * math.sin(2 * math.pi * j / 32), 0.3 * r * (1 - math.cos(2 * math.pi * j / 32)), 0))
          for j in range(32)], 0.08 * r, "gold", bones, closed=True, sides=8, gloss=0.75)


def sphere(c, r, color, bones, gloss=0.3, slot=False, zone="back", n=20, fuzz=0.0):
    rows = []
    for i in range(1, n):
        th = math.pi * i / n
        row = []
        for j in range(2 * n):
            ph = 2 * math.pi * j / (2 * n)
            u = Vector((math.sin(th) * math.sin(ph), math.cos(th), math.sin(th) * math.cos(ph)))
            # The slot across the bell's lower half: a dark band facing out.
            dark = 0.0
            if slot and u.z > 0:
                # The slot up from the bottom, a round hole at its top.
                d = min(max(abs(u.x) - 0.07, u.y + 0.3),
                        math.hypot(u.x, (u.y + 0.32) * 1.0) - 0.14)
                dark = 1 - smoothstep(-0.02, 0.02, d)
                # ...and the slot runs on under the bell's bottom.
            if slot and u.y < -0.3:
                dark = max(dark, 1 - smoothstep(0.05, 0.08, abs(u.x)))
            p = c + Vector((r.x * u.x, r.y * u.y, r.z * u.z)) * (1 - 0.15 * dark)
            row.append(vert(p, color, "ink", 0.85 * dark, gloss=gloss, fuzz=fuzz, bones=bones, zone=zone))
        rows.append(row)
    top = vert(c + Vector((0, r.y, 0)), color, gloss=gloss, fuzz=fuzz, bones=bones, zone=zone)
    bot = vert(c - Vector((0, r.y, 0)), color, gloss=gloss, fuzz=fuzz, bones=bones, zone=zone)
    first = len(faces)
    grid([list(reversed(r_)) for r_ in rows], True, color, close_top=top, close_bottom=bot)
    face_out(first)


# ---- ears: big fox ears tilted out, a thick rim, a hollow lined with fluff ----
EAR_W = 0.225
# Its root and tip: out to the side, above the head's middle, forward.
EAR_ROOT, EAR_TIP = (0.19, 0.21, -0.06), (0.425, 0.66, -0.06)


def ear(s):
    bone = f"ear_{'l' if s > 0 else 'r'}"
    bones = ((bone, 1.0),)
    # The root sinks well into the head (the hair hides the rest), so
    # nothing shows between them.
    # (measured over the sheet's front and side views with the hair on:
    # the tip 0.04 higher than it was, a little further out and forward,
    # the ear broader)
    base, tip = (Vector((s * x, HEAD_C.y + y, z)) for x, y, z in (EAR_ROOT, EAR_TIP))
    axis = (tip - base).normalized()
    across = Vector((1, 0, 0)) - axis * axis.x
    across.normalize()
    fwd = axis.cross(across).normalized()
    if fwd.z < 0:
        fwd = -fwd
    # Turned a little out to the side, as the sheet's ears face.
    turn = math.radians(32) * s
    fwd, across = (fwd * math.cos(turn) + across * math.sin(turn) * -1,
                   across * math.cos(turn) + fwd * math.sin(turn))
    length = (tip - base).length
    n_al, n_ar = 30, 40
    rows = []
    for i in range(n_al + 1):
        t = i / n_al
        w = EAR_W * (1 - t) ** 0.72 * (1 + 0.32 * math.sin(math.pi * t)) + 0.004
        d = 0.105 * (1 - t) ** 0.7 + 0.006
        cup = 0.75 * d * smoothstep(0.1, 0.25, t) * (1 - smoothstep(0.72, 0.95, t))
        # The outer edge bows out, the inner edge is straighter.
        bow = 0.035 * math.sin(math.pi * t) * (1 - t)
        c = base + axis * (length * t)
        row = []
        for j in range(n_ar):
            a = 2 * math.pi * j / n_ar
            ca, sa = math.cos(a), math.sin(a)
            if sa < 0:
                v = d * sa
            else:
                # A rim round the hollow: thick at the edges, sunk between.
                v = d * 0.55 * sa - cup * max(0.0, 1 - ca * ca) ** 1.5
            x = w * ca + (bow * max(0.0, ca * s) if s else 0.0)
            p = c + across * x + fwd * v
            inner = (sa > 0) * (1 - smoothstep(0.62, 0.8, abs(ca))) * smoothstep(0.06, 0.16, t) \
                * (1 - smoothstep(0.8, 0.92, t))
            row.append(vert(p, "hair" if inner < 0.5 else "blush", "fluff" if inner < 0.5 else "fluff", 2 * inner if inner < 0.5 else 1.0 - 0.75 * (2 * inner - 1), gloss=0.05, fuzz=0.6, bones=bones, zone="head"))
        rows.append(row)
    top = vert(tip, "hair", bones=bones, zone="head")
    grid(rows, True, "hair", close_bottom=top)
    # Fluff lining the hollow: soft flat locks overlapping from its foot,
    # fanned up and out, the tips curling forward over the rim.
    for k, (ca, t0, ln, wd) in enumerate((
            (-0.62, 0.2, 0.2, 0.04), (0.62, 0.2, 0.2, 0.04), (-0.4, 0.12, 0.25, 0.05), (0.4, 0.12, 0.25, 0.05),
            (-0.15, 0.08, 0.29, 0.055), (0.17, 0.1, 0.27, 0.05), (0.0, 0.04, 0.2, 0.06))):
        w = EAR_W * (1 - t0) ** 0.72
        root = base + axis * (length * t0) + across * (w * ca)
        pts, nrm = [], []
        for i in range(13):
            u = i / 12
            # Up from the foot and in toward the middle at the edges, as
            # the fluff in a fox's ear lies across it.
            pts.append(root + axis * (ln * u) + across * (-0.06 * ca * u * u)
                       + fwd * (-0.004 + 0.035 * u - 0.012 * u * u + 0.002 * k))
            nrm.append((fwd - axis * 0.3 * u).normalized())
        lock(pts, nrm, lambda u, wd=wd: wd * (1 - u ** 1.6) ** 0.9 * min(1.0, 0.6 + 2 * u) + 0.002,
             0.014, "fluff", bones, zone="head")


def lock(pts, nrm, width, thick, color, bones, zone="head", around=12):
    """A flat lock along `pts`, lens-shaped across (`width(u)` wide,
    `thick` deep along `nrm`), coming to a point."""
    rows = []
    n = len(pts)
    for i, (p, nm) in enumerate(zip(pts, nrm)):
        d = (pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)]).normalized()
        acr = d.cross(nm).normalized()
        up = acr.cross(d).normalized()
        u = i / (n - 1)
        w = width(u)
        th = thick * (1 - u) ** 0.6 + 0.0015
        row = []
        for j in range(around):
            a = 2 * math.pi * j / around
            row.append(vert(p + acr * (w * math.cos(a)) + up * (th * math.sin(a)), color,
                            gloss=0.15, fuzz=0.3, bones=bones, zone=zone))
        rows.append(row)
    first = len(faces)
    cap = vert(pts[-1] + (pts[-1] - pts[-2]).normalized() * 0.004, color, bones=bones, zone=zone)
    grid(rows, True, color, close_bottom=cap)
    # Each lock faces out on its own (the ear's own test can't judge them).
    face_out(first)


# ---- the tails: nine plumes fanned from one root -------------------------------
# The beast form's nine plumes (Roger, 2026-11-24: 「尾巴好像還是獸型的時候
# 比較好一點」): the same centre lines and widths as gen_tails.py draws
# them, plump teardrops of fluff packed like petals, white with only the
# ends coloured, the point a brush tip; plush, not shiny. Fanned from one
# root (the sheet's 腰椎尾部基部銜接點). Where the root sits: the 三視圖
# (人型形態) and the 3D viewport sheet have the tails leave her back just
# under the long hair's ends, behind the top of the skirt (the turnaround's
# back view marks the socket higher, in a parting of the hair). Under the
# hair, every hairdo stays as it is.
TAIL_ROOT_PY = 505
TAIL_SEG = gen_tails.SEG
# The beast form's plumes, as they are (Roger, 2026-11-25: 「尾巴可以沿用獸
# 型態」): as long, as fat, fanned as wide; her coats colour them as its do.
TAIL_SPREAD = gen_tails.PRESETS["quad"]["spread"]  # degrees either side of upright
TAIL_LENGTH = gen_tails.PRESETS["quad"]["length"]
TAIL_WIDE = gen_tails.PRESETS["quad"]["wide"]
TAIL_LEAN = 1.0  # how far back they set off (the beast form's 1)
# Their roots full, not the beast form's narrow ones (Roger's thirty-seventh
# pass: 「人型九尾，尾巴和身體有距離」): her robe is slim where the beast's
# rump fluff hid them, and walking, side on, the nine thin stems left a gap
# between her back and where the plumes swell. Each plume is at least this
# half-width up to its fullest, so the nine leave her back as one fluffy
# root.
TAIL_ROOT_FULL = 0.26
# How far into her robe's back the nine meet (0.03 before the full roots:
# sunk deeper, walking side on the fan still starts at her back).
TAIL_SINK = 0.09
TAIL_STEPS = 60  # rings along a plume
TAIL_COLS = 48


def tail_root():
    """Where the nine meet: on the robe's back, sunk into it."""
    _, _, back = robe_at(TAIL_ROOT_PY)
    return Vector((0.0, Y(TAIL_ROOT_PY), -back + TAIL_SINK))


def tail_hide():
    """How low hair may hang in the middle of her back: further down it
    comes out in front of the tails' root, seen from behind (the hair hangs
    further back than where the tails leave her)."""
    return tail_root().y + 0.19


def tail_bones(i, s):
    """Tail `i`'s bones at `s` along it: each segment's middle on its own
    bone, blending to the next between."""
    names = [f"tail{i + 1}{seg}" for seg in TAIL_SEG]
    f = min(max(s * len(names) - 0.5, 0.0), len(names) - 1.0)
    k = min(int(f), len(names) - 2)
    t = f - k
    return ((names[k], 1.0 - t), (names[k + 1], t))


def tail_color(s, lick):
    """As the beast form's plumes are tinted (chonkgene-render's
    mesh/locks.rs): white, climbing to the middle colour and on to the
    tip's without a band, a lock's point (`lick`) carrying it further."""
    s += 0.09 * (lick - 0.5)
    to_tip = smoothstep(0.7, 0.93, s)
    if to_tip > 0.0:
        return "tailmid", "tailtip", to_tip
    return "fur", "tailmid", smoothstep(0.5, 0.7, s)


# The locks on her plumes, as the beast form's (mesh/locks.rs, the same
# rows and strands): how tall, a share of the plume's half-width.
TAIL_LOCKS = 0.15
TAIL_ROUND, TAIL_STRANDS, STRANDS_SHARE = 5, 8, 0.6
TAIL_ROWS = ((0.06, 0.56), (0.32, 0.5), (0.58, 0.4))


def tail_fur(i, along, turn):
    """The fur of plume `i` at `along` it and `turn` round it (0 … 1), as
    the beast form's (mesh/locks.rs `fur`): how high it stands, how far it
    carries the tint out, and how deep in a parting it is, 0 … 1."""
    sway = 0.1 * math.sin(along * 4.0 + 1.7 * i) + 0.12 * along
    turned = (turn + sway) * TAIL_STRANDS
    gap = round(turned)
    g = gap % TAIL_STRANDS
    back = smoothstep(0.0, 0.42, abs(turned - gap))
    deep = (0.45 + 0.55 * unlike(i, 90, g, 1)) * (1.0 - smoothstep(0.88, 1.0, along))
    parting = deep * (1.0 - back)
    top = 0.0
    for row, (start, long) in enumerate(TAIL_ROWS):
        for k in range(TAIL_ROUND):
            j = lambda salt: unlike(i, row, k, salt) - 0.5
            middle = (k + 0.5 * row + 0.35 * j(1)) / TAIL_ROUND
            v = (along - start - 0.08 * j(3)) / (long * (1.0 + 0.25 * j(2)))
            if not 0.0 <= v < 1.0:
                continue
            u = turn + sway - middle
            u -= round(u)
            wide = 0.66 * (1.0 - v ** 2.2) / TAIL_ROUND
            across = max(0.0, 1.0 - (u / max(wide, 1e-4)) ** 2)
            top = max(top, smoothstep(0.05, 0.75, v) * across * (1.0 - 0.6 * smoothstep(0.75, 1.0, v)))
    high = STRANDS_SHARE * (1.0 - parting) + (1.0 - STRANDS_SHARE) * top
    return high, 0.6 * back * deep + 0.4 * top, parting


def tail_frame(d):
    """A cone's width and depth for direction `d`, as the round cones of the
    beast form lie (rot (a, 0, g) squeezes local z): across, world x as
    square to `d` as it goes; the flat side square to both."""
    dy, dz = d.y, d.z
    yz = math.hypot(dy, dz)
    depth = Vector((0.0, -dz / yz, dy / yz))
    across = Vector((yz, -d.x * dy / yz, -d.x * dz / yz))
    return across, depth


def tail_radius(s):
    """A plume's half-width a fraction `s` out: the beast form's, its root
    filled out to TAIL_ROOT_FULL."""
    r = gen_tails.radius(s, TAIL_WIDE)
    return max(r, TAIL_ROOT_FULL * TAIL_WIDE) if s < 0.42 else r


def tail_line(i):
    """Plume `i`'s middle line, as gen_tails.py `line` gives it."""
    return gen_tails.line(i, tuple(tail_root()), TAIL_LENGTH, TAIL_SPREAD, TAIL_STEPS, TAIL_LEAN)


def tail(i):
    steps = list(tail_line(i))
    pts = [Vector(p) for p, _, _, _, _ in steps]
    dirs = [Vector(d) for _, d, _, _, _ in steps]
    pts.append(pts[-1] + dirs[-1] * steps[-1][2])
    n = len(pts)
    names = [f"tail{i + 1}{seg}" for seg in TAIL_SEG]
    per = TAIL_STEPS // len(names)
    for k, name in enumerate(names):
        PIVOTS[name] = pts[k * per].copy()
        PARENTS[name] = "hips" if k == 0 else names[k - 1]

    def ring(c, tan, r, s):
        across, depth = tail_frame(tan)
        out = []
        for j in range(TAIL_COLS):
            a = 2 * math.pi * j / TAIL_COLS
            high, lick, parting = tail_fur(i, s, j / TAIL_COLS)
            much = smoothstep(0.04, 0.24, s)
            k = r + TAIL_LOCKS * max(r, 0.1) * (high - 0.75) * much * smoothstep(0.0, 0.06, r)
            a_, b_, t_ = tail_color(s, lick)
            i_v = vert(c + across * (k * math.cos(a)) + depth * (k / gen_tails.FLAT * math.sin(a)),
                       a_, b_, t_, gloss=0.0, fuzz=1.0, bones=tail_bones(i, s), zone="tail")
            # The partings are in the locks' shade.
            GROOVES[i_v] = much * parting
            out.append(i_v)
        return out

    rings = []
    # The root a round end, as a round cone's is, then along the plume, then
    # the point's little ball.
    r0, t0 = tail_radius(0.0), dirs[0]
    for beta in (60, 30):
        b = math.radians(beta)
        rings.append(ring(pts[0] - t0 * (r0 * math.sin(b)), t0, r0 * math.cos(b), 0.0))
    for k, p in enumerate(pts):
        tan = (dirs[max(k - 1, 0)] + dirs[min(k, n - 2)]).normalized()
        s = k / (n - 1)
        rings.append(ring(p, tan, tail_radius(s), s))
    r1, t1 = tail_radius(1.0), dirs[-1]
    for beta in (30, 60):
        b = math.radians(beta)
        rings.append(ring(pts[-1] + t1 * (r1 * math.sin(b)), t1, r1 * math.cos(b), 1.0))
    first = len(faces)
    root = vert(pts[0] - t0 * r0, "fur", gloss=0.0, fuzz=1.0, bones=tail_bones(i, 0.0), zone="tail")
    point = vert(pts[-1] + t1 * r1, "tailtip", gloss=0.0, fuzz=1.0, bones=tail_bones(i, 1.0), zone="tail")
    grid(rings, True, "fur", close_top=root, close_bottom=point)
    face_out(first)


# Which way the stem's vertices face once it is drawn out (as made, it is
# nearly a flat disc in among the plumes' roots, facing back and in their
# shade).
FACING = {}


# Rows of locks along the root of her tails.
STEM_LOCKS = 3.4


def stem():
    """The fluffy root the nine grow out of, from her robe's back to where
    they meet. The app sets the tails back behind her, out of her long hair
    (`Gait::tails_back`), so seen from the
    side they hung in the air behind her: this is drawn out between, its
    near end on her hips' bone, its far end on the middle tail's."""
    root = tail_root()
    rows, cols = 48, 72
    rings = []
    for i in range(rows):
        t = i / (rows - 1)
        w = smoothstep(0.0, 1.0, t)
        r = lerp(0.25, 0.44, t ** 1.2)
        # Low, flat on top (her long hair ends there) and full below.
        c = root + Vector((0.0, lerp(-0.13, -0.115, t), 0.1 - 0.14 * t))
        ring = []
        for j in range(cols):
            a = 2 * math.pi * j / cols
            # Locks lying back along it over each other, strands in them,
            # as on the plumes: smooth, drawn out so far, it was a log.
            lobe = abs(math.cos(3.5 * a + 0.5 * math.pi * STEM_LOCKS * t))
            f = STEM_LOCKS * t - 0.55 * lobe ** 1.5 + 0.55
            f -= math.floor(f)
            lift = f * (1.0 - smoothstep(0.84, 1.0, f)) * smoothstep(0.0, 0.12, t) * (1.0 - smoothstep(0.88, 1.0, t))
            g = 0.5 - 0.5 * math.cos(14.0 * a + 1.6 * math.sin(3.0 * t + a))
            # (lying flatter on top, where her hair's ends rest on it)
            deep = 0.3 - 0.2 * max(0.0, math.sin(a))
            k = r * (1.0 + 0.07 * (g - 0.6) + deep * (lift - 0.4))
            up = lerp(0.5, 0.4, t) if math.sin(a) > 0 else lerp(0.68, 0.85, t)
            i_v = vert(c + Vector((1.1 * k * math.cos(a), up * k * math.sin(a), 0.0)), "fur", gloss=0.0, fuzz=1.0,
                       bones=(("hips", 1.0 - w), ("tail5", w)), zone="tail")
            GROOVES[i_v] = max(0.4 * (1.0 - g) ** 1.5, 0.5 * (1.0 - smoothstep(0.0, 0.3, f)))
            FACING[i_v] = Vector((math.cos(a), math.sin(a), 0.0))
            ring.append(i_v)
        rings.append(ring)
    first = len(faces)
    near = vert(root + Vector((0, -0.12, 0.1)), "fur", gloss=0.0, fuzz=1.0, bones=(("hips", 1.0),), zone="tail")
    far = vert(root + Vector((0, -0.08, -0.04)), "fur", gloss=0.0, fuzz=1.0, bones=(("tail5", 1.0),), zone="tail")
    grid(rings, True, "fur", close_top=near, close_bottom=far)
    face_out(first)


def tails():
    for i in range(9):
        tail(i)
    stem()


# ---- normals, occlusion, out ---------------------------------------------------
def piece(build, *args):
    """Build a piece, then turn its triangles outward if they face in (by
    its signed volume: each piece is near enough closed)."""
    first = len(faces)
    build(*args)
    vol = 0.0
    banded = set(BANDED)
    if all(i in banded for i in range(first, len(faces))):
        print(f"{build.__name__}{args}: {len(faces) - first} triangles (bands)")
        return
    # Bands, tubes, balls and locks have faced themselves already.
    done = ORIENTED | banded
    own = [i for i in range(first, len(faces)) if i not in done]
    for i in own:
        a, b, c = faces[i]
        vol += verts[a][0].dot(verts[b][0].cross(verts[c][0]))
    if vol < 0:
        for i in own:
            a, b, c = faces[i]
            faces[i] = (a, c, b)
    print(f"{build.__name__}{args}: {len(faces) - first} triangles"
          f"{' (turned)' if vol < 0 else ''}")


def normals():
    acc = [Vector() for _ in verts]
    for a, b, c in faces:
        pa, pb, pc = verts[a][0], verts[b][0], verts[c][0]
        n = (pb - pa).cross(pc - pa)
        for i in (a, b, c):
            acc[i] += n
    return [n.normalized() if n.length > 1e-12 else Vector((0, 1, 0)) for n in acc]


# ---- hair: long and straight, three hairdos ---------------------------------
# Measured off the sheet's turnaround (its hair is let down): the crown at
# y 65, the sides 0.41 out at the cheeks, the back of the head 0.47 behind
# her middle, the fringe bulging to 0.35 forward over the brow; the long
# hair hangs behind her arms and shoulders as a curtain (0.44 out at the
# sides, 0.47 to 0.40 behind), the tips at the sash (y 495). The hairdos
# (三款直髮造型) share the fringe and the locks framing the face.
SHELL_C = Vector((0.0, 0.76, -0.06))
SHELL_R = Vector((0.41, 0.42, 0.41))
HAIR_TIPS = Y(497)
HAIR_GLOSS, HAIR_FUZZ = 0.16, 0.2
# A little of the tips' colour all over, so the white hair has some depth.
HAIR_SHADE = 0.1
# How dark the grooves between clumps are (as occlusion).
GROOVE_DARK = 0.45
GROOVES = {}
ALONG, LOCK_AROUND = 32, 14
# The parting, on her left (the sheet's front view), degrees round from
# the front.
PART = 22
# Fine strands to each big one, over her head and down the long hair.
FINE = 3


def ediv(a, b):
    return Vector((a.x / b.x, a.y / b.y, a.z / b.z))


def emul(a, b):
    return Vector((a.x * b.x, a.y * b.y, a.z * b.z))


def on_shell(phi, theta, off=0.0):
    """On the hair's shell at turn `phi` (degrees, 0 facing you, + to her
    left) and height `theta`, `off` further out."""
    p, t = math.radians(phi), math.radians(theta)
    u = Vector((math.sin(p) * math.cos(t), math.sin(t), math.cos(p) * math.cos(t)))
    q = SHELL_C + emul(SHELL_R, u)
    n = ediv(q - SHELL_C, emul(SHELL_R, SHELL_R)).normalized()
    return q + n * off


def off_head(p, clear):
    """`p` pushed out of the head (and her lower face) until `clear` off it."""
    for c, r in ((HEAD_C, HEAD_R), (JAW_C, JAW_R)):
        q = ediv(p - c, r)
        want = 1.0 + clear / min(r)
        if q.length < want:
            p = c + emul(r, q * (want / q.length))
    return p


def curve(pts, n):
    """`n` points along a Catmull-Rom curve through `pts` (3D)."""
    pts = [Vector(p) for p in pts]
    ext = [pts[0] * 2 - pts[1]] + pts + [pts[-1] * 2 - pts[-2]]
    segs = len(pts) - 1
    out = []
    for i in range(n):
        u = i / (n - 1) * segs
        k = min(int(u), segs - 1)
        t = u - k
        p0, p1, p2, p3 = ext[k], ext[k + 1], ext[k + 2], ext[k + 3]
        out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                          + (-p0 + 3 * p1 - 3 * p2 + p3) * t * t * t))
    return out


def clump(path, width, thick, *, clear=0.02, up=None, colors=("hair", "hairtip"), tip=0.72,
          bones=lambda t: (("head", 1.0),), root=0.15, point=1.6, flat=0.45, closed=False,
          edge=0.7, gloss=HAIR_GLOSS):
    """A lock of hair along `path`: a lens-shaped section (full on top,
    flatter underneath, sharp at its edges) `width` across and `thick` deep
    (numbers, or functions of t: 0 root … 1 tip), kept `clear` off the
    head; `up` the way its top faces (out from the head by default). Its
    colour turns to the tip's from `tip` of the way on; it swells from
    `root` to full and tapers to a point (`point`: higher keeps it full
    longer). Its edges and underside are shaded as grooves (`edge`), so
    each lock stands out from the ones beside it."""
    pts = [off_head(p, clear) for p in curve(path, ALONG)]
    first, first_face = len(verts), len(faces)
    rings = []
    for i, p in enumerate(pts):
        t = i / (ALONG - 1)
        tan = (pts[min(i + 1, ALONG - 1)] - pts[max(i - 1, 0)]).normalized()
        n = up(p, t) if up else ediv(p - HEAD_C, emul(HEAD_R, HEAD_R)).normalized()
        b = tan.cross(n).normalized()
        n = b.cross(tan).normalized()
        if closed:
            k = 1.0
        else:
            k = (smoothstep(0.0, root, t) * 0.6 + 0.4) if root > 0 else 1.0
            k *= max(1.0 - t ** point, 0.0) ** 0.55
        w = max((width(t) if callable(width) else width) * k, 0.003)
        h = (thick(t) if callable(thick) else thick) * (1.0 if closed else max(k, 0.25))
        h = max(h * (k ** 0.3 if not closed else 1.0), 0.003)
        ring = []
        for j in range(LOCK_AROUND):
            a = 2 * math.pi * j / LOCK_AROUND
            x, y = math.cos(a), math.sin(a)
            q = p + b * (w * x) + n * (h * y * (1.0 if y > 0 else flat))
            mix = smoothstep(tip, 1.0, t) if tip < 1.0 else 0.0
            if colors[0] == "hair":
                mix = HAIR_SHADE + (1.0 - HAIR_SHADE) * mix
            i_v = vert(q, colors[0], colors[1], mix, gloss, HAIR_FUZZ, bones(t), "head")
            GROOVES[i_v] = edge * min(smoothstep(0.7, 1.0, abs(x)) * 0.9 + (0.3 if y < -0.5 else 0.0), 1.0)
            ring.append(i_v)
        rings.append(ring)
    grid(rings, True, None)
    for ring, top in ((rings[0], True), (rings[-1], False)):
        c = sum((verts[i][0] for i in ring), Vector()) / LOCK_AROUND
        v0 = verts[ring[0]]
        centre = vert(c, v0[1], v0[2], v0[3], gloss, HAIR_FUZZ, v0[6], "head")
        for j in range(LOCK_AROUND):
            a, b_ = ring[j], ring[(j + 1) % LOCK_AROUND]
            faces.append((centre, b_, a) if top else (centre, a, b_))
    face_out(first_face)


def unlike(*k):
    """No two locks quite alike: a number 0 … 1 from whole numbers `k`."""
    h = 0
    for i in k:
        h = (h * 0x9E3779B1 + int(i) + 0x7F4A7C15) & 0xFFFFFFFF
        h = ((h ^ (h >> 15)) * 0x2C1B3C6D) & 0xFFFFFFFF
    return ((h ^ (h >> 13)) & 0xFFFF) / 65535


def tress(path, width, thick, strands=4, *, clear=0.02, up=None, tip=0.45,
          bones=lambda t: (("head", 1.0),), root=0.2, reach=0.2, end=0.55, thin=0.45,
          flat=0.35, wrap=2.2, edge=0.35, n_al=30, seed=0, foot=0.45,
          fade=None, tint=1.0):
    """A tress along `path`: a flat lock `width` across and `thick` deep,
    `strands` strands lying side by side in it, a fine parting between each
    two, every strand coming to a point of its own at the end (the middles
    of the strands reach furthest, the partings `reach` of the length less;
    no two strands as long). It swells from `root`, narrows from `end` on to
    `thin` of its width, lies round the head (`wrap` one over how far it
    curves round), and turns to the tip's colour from `tip` on. Its root is
    `foot` as thick as the rest; it thins to nothing from `fade` on (`end`
    unless given), and its very ends are `tint` of the way to the tip's
    colour. As `clump` otherwise."""
    pts = [off_head(p, clear) for p in curve(path, 40)]
    first_face = len(faces)
    def at(tt):
        u = min(max(tt, 0.0), 1.0) * 39
        k = min(int(u), 38)
        tan = (pts[min(k + 2, 39)] - pts[max(k - 1, 0)]).normalized()
        return pts[k].lerp(pts[k + 1], u - k), tan
    fade = end if fade is None else fade
    cols = 6 * strands
    long = [1.0 - 0.16 * unlike(seed, k, 5) for k in range(strands)]
    rings = []
    for i in range(n_al):
        v = i / (n_al - 1)
        tops, unders = [], []
        for j in range(cols + 1):
            x = -1.0 + 2.0 * j / cols
            k = min((x + 1.0) / 2.0 * strands, strands - 1e-6)
            g = math.sin(math.pi * (k - math.floor(k))) ** 0.7  # 0 on a parting, 1 on a strand's back
            sharp = 1.0 - abs(2.0 * (k - math.floor(k)) - 1.0)
            tt = v * lerp(1.0 - reach, long[int(k)], sharp)
            p, tan = at(tt)
            n = up(p, tt) if up else ediv(p - HEAD_C, emul(HEAD_R, HEAD_R)).normalized()
            b = tan.cross(n).normalized()
            n = b.cross(tan).normalized()
            swell = 0.45 + 0.55 * smoothstep(0.0, root, v)
            w = (width(v) if callable(width) else width) * swell * lerp(1.0, thin, smoothstep(end, 1.0, v))
            h = thick * lerp(foot, 1.0, smoothstep(0.0, root, v)) * (1.0 - smoothstep(fade, 1.0, v)) ** 0.8
            round_ = math.sqrt(max(0.0, 1.0 - x * x))
            lie = p + b * (w * x) - n * (wrap * (w * x) ** 2 / 2)
            relief = min(0.009, 0.25 * w / strands) * (g - 0.6) * smoothstep(0.0, 0.2, v)
            mix = HAIR_SHADE + (tint - HAIR_SHADE) * smoothstep(tip, 1.0, tt)
            dark = 0.85 * (1.0 - g) ** 2 * smoothstep(0.05, 0.25, v)
            for y, row in ((h * round_ + relief * (round_ > 0.1), tops), (-h * flat * round_ - 0.001, unders)):
                i_v = vert(lie + n * y, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, bones(tt), "head")
                GROOVES[i_v] = min(1.0, max(dark, edge * smoothstep(0.75, 1.0, abs(x)))) if row is tops else 0.5
                row.append(i_v)
        rings.append(tops + unders[::-1])
    grid(rings, True, None)
    for ring, top in ((rings[0], True), (rings[-1], False)):
        for j in range(cols):
            a, b_, c, d = ring[j], ring[j + 1], ring[-2 - j], ring[-1 - j]
            faces.extend([(a, c, b_), (a, d, c)] if top else [(a, b_, c), (a, c, d)])
    face_out(first_face)


def hairline(phi):
    """How far down the hair's main mass comes (shell height, degrees) at
    turn `phi`: above the brow in front (the fringe covers the rest),
    down past the temples at the sides, to the nape behind."""
    a = abs(phi)
    if a < 40:
        return 42.0
    if a < 100:
        return 42.0 - 45.0 * smoothstep(40, 100, a)
    # Behind, it is swept up to the knot, over the top of the long hair
    # (which comes out from under it).
    return -3.0 + 19.0 * smoothstep(100, 172, a)


def scalp(knot=None, grooves=9, low=hairline, tuck_all=False):
    """The hair's main mass: one sheet over the shell down to the hairline
    (`low`), its lower edge coming in onto the head (all round with
    `tuck_all`, where no long hair hangs from under it); with `knot` (a
    point on the shell, or several), grooved along the way the hair is
    combed to the nearest, gathered tight there."""
    rows, cols = 48, 260
    knots = [] if knot is None else (knot if isinstance(knot, list) else [knot])
    frames = []
    for k_ in knots:
        toward = ediv(k_ - SHELL_C, SHELL_R).normalized()
        e1 = (Vector((1, 0, 0)) - toward * toward.x).normalized()
        frames.append((toward, e1, toward.cross(e1)))
    first_face = len(faces)
    rows_v = []
    for i in range(rows + 1):
        row = []
        for j in range(cols):
            phi = -180 + 360 * j / cols
            bottom = low(phi)
            u = i / rows
            theta = bottom + (89.5 - bottom) * u
            pr, tr = math.radians(phi), math.radians(theta)
            q = Vector((math.sin(pr) * math.cos(tr), math.sin(tr), math.cos(pr) * math.cos(tr)))
            off, groove = 0.0, 0.0
            if frames:
                toward, e1, e2 = max(frames, key=lambda f: q.dot(f[0]))
                # Between two knots, a parting: the strands of either side
                # smooth out toward it.
                near = sorted((q.dot(f[0]) for f in frames), reverse=True)
                side = smoothstep(0.0, 0.22, near[0] - near[1]) if len(near) > 1 else 1.0
                ang = math.acos(max(-1.0, min(1.0, q.dot(toward))))
                psi = math.atan2(q.dot(e2), q.dot(e1))
                g = (0.5 + 0.5 * math.cos(grooves * psi)) ** 0.6
                amp = 0.01 * smoothstep(0.15, 0.7, ang) * smoothstep(0.0, 0.1, u) * side
                off += amp * (g - 0.6)
                groove = 0.35 * (1.0 - g) ** 2 * smoothstep(0.15, 0.7, ang)
                # Finer strands between them, combed the same way.
                fine = 0.5 + 0.5 * math.cos(FINE * grooves * psi + 1.7 * math.sin(3 * psi))
                off += 0.4 * amp * (fine ** 0.6 - 0.6)
                groove = max(groove, 0.3 * (1.0 - fine) ** 2 * smoothstep(0.12, 0.5, ang)) * side
                off -= 0.012 * (1.0 - side) ** 2
                groove = max(groove, 0.7 * (1.0 - side) ** 3)
                off -= 0.02 * (1.0 - smoothstep(0.0, 0.3, ang))
            else:
                # Combed straight down from the crown.
                g = (0.5 + 0.5 * math.cos(grooves * pr)) ** 0.6
                off += 0.012 * (g - 0.6) * smoothstep(0.0, 0.1, u)
                groove = 0.7 * (1.0 - g) ** 2 * (1 - smoothstep(0.8, 1.0, u))
            # The lower edge comes in onto the head, so no edge hangs in
            # the air; behind, it sinks into the long hair hanging there.
            tuck = 1.0 if tuck_all else 1.0 - smoothstep(95, 125, abs(phi))
            pos = on_shell(phi, theta, off - 0.04 * (1.0 - tuck) * (1.0 - smoothstep(0.0, 0.22, u)))
            if u < 0.25 and tuck > 0:
                on_head = HEAD_C + emul(HEAD_R, ediv(pos - HEAD_C, HEAD_R).normalized())
                pos = pos.lerp(off_head(on_head, 0.01), tuck * (1.0 - smoothstep(0.0, 0.25, u)))
            i_v = vert(pos, "hair", "hairtip", HAIR_SHADE, HAIR_GLOSS, HAIR_FUZZ, (("head", 1.0),), "head")
            GROOVES[i_v] = groove
            row.append(i_v)
        rows_v.append(row)
    grid(rows_v, True, None)
    # Out from the head.
    a, b, c = faces[first_face + cols * rows]
    nrm = (verts[b][0] - verts[a][0]).cross(verts[c][0] - verts[a][0])
    if nrm.dot(verts[a][0] - SHELL_C) < 0:
        faces[first_face:] = [(x, z, y) for x, y, z in faces[first_face:]]
    ORIENTED.update(range(first_face, len(faces)))


def face_point(x, y, out):
    """In front of her face at (x, y), `out` off it."""
    k = 1.0 - (x / HEAD_R.x) ** 2 - ((y - HEAD_C.y) / HEAD_R.y) ** 2
    p = Vector((x, y, HEAD_C.z + HEAD_R.z * math.sqrt(max(k, 0.0))))
    n = ediv(p - HEAD_C, emul(HEAD_R, HEAD_R)).normalized()
    return p + n * out


# The fringe's locks, from her right temple to her left: the turn each hangs
# at on the way down, and where its point is in front of her face.
FRINGE = [(-74, -0.41, 0.60), (-54, -0.375, 0.655), (-36, -0.275, 0.695), (-18, -0.15, 0.735), (0, -0.02, 0.765),
          (18, 0.115, 0.755), (36, 0.225, 0.71), (54, 0.33, 0.66), (74, 0.41, 0.60)]


def fringe():
    """The fringe, parted on her left: one mass of hair out of the parting,
    combed down the front of her head and across her brow to either side,
    its strands running with it, its lower edge falling in soft points,
    higher in the middle, where the crest shows. (Made of separate locks
    laid over each other it was lumpy, and ended in a row of teeth.)"""
    locks, per, rows = len(FRINGE) - 1, 16, 34
    cols = locks * per
    first_face = len(faces)
    outer, inner = [], []
    def path(k):
        i = min(int(k), locks - 1)
        phi, x, y = (lerp(a, b, k - i) for a, b in zip(FRINGE[i], FRINGE[i + 1]))
        f = k - math.floor(k)
        lock = min(int(k), locks - 1)
        point = (1.0 - abs(2.0 * f - 1.0)) ** 1.2
        y += 0.075 * (1.0 - point) - 0.02 * unlike(lock, 7)
        # Each lock's point swings out from the parting a little.
        x += math.copysign(0.035 * point, phi - PART)
        phi_end = math.degrees(math.asin(max(-0.95, min(0.95, x / 0.42))))
        root = PART + (phi - PART) * 0.12
        # (it stands 0.15 to 0.2 off the brow: the sheet's fringe bulges
        # 0.35 forward at y 0.94)
        # (over the brow it hangs straight down: her brow slopes back under
        # it)
        brow, end = on_shell(lerp(phi, phi_end, 0.5), 27, -0.02), face_point(x, y, 0.04)
        hang = brow.lerp(end, 0.55)
        pts = curve([on_shell(root, 84, -0.05), on_shell(lerp(PART, phi, 0.4), 64, -0.012),
                     on_shell(lerp(PART, phi, 0.78), 43, 0.0), brow,
                     hang + (hang - HEAD_C).normalized() * 0.022, end], rows)
        return pts, f, lock
    columns = [path(min(locks * j / cols, locks - 1e-6)) for j in range(cols + 1)]
    for i in range(rows):
        v = i / (rows - 1)
        o_row, i_row = [], []
        for j, (pts, f, lock) in enumerate(columns):
            p = off_head(pts[i], 0.03)
            n = ediv(p - HEAD_C, emul(HEAD_R, HEAD_R)).normalized()
            back = 0.5 - 0.5 * math.cos(2 * math.pi * f)
            fine = 0.5 - 0.5 * math.cos(2 * math.pi * (FINE * f + 0.25 * math.sin(3 * v + lock)))
            much = smoothstep(0.1, 0.55, v)
            p = p + n * ((0.026 * (back - 0.5) + 0.005 * (fine - 0.5)) * much)
            th = 0.05 * (1.0 - smoothstep(0.55, 1.0, v)) + 0.004
            edge = min(j, cols - j) / per
            th *= 0.3 + 0.7 * smoothstep(0.0, 0.7, edge)
            mix = HAIR_SHADE + (0.4 - HAIR_SHADE) * smoothstep(0.55, 1.0, v)
            a = vert(p, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, (("head", 1.0),), "head")
            b = vert(off_head(p - n * th, 0.008), "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, (("head", 1.0),), "head")
            GROOVES[a] = max(0.75 * (1.0 - back) ** 2, 0.3 * (1.0 - fine) ** 2) * much
            GROOVES[b] = 0.6
            o_row.append(a)
            i_row.append(b)
        outer.append(o_row)
        inner.append(i_row)
    grid(outer, False, None)
    grid([list(reversed(r)) for r in inner], False, None)
    for side in (0, cols):
        col_o = [r[side] for r in outer]
        col_i = [r[side] for r in inner]
        grid([col_o, col_i] if side else [col_i, col_o], False, None)
    grid([outer[0], inner[0]], False, None)
    grid([inner[-1], outer[-1]], False, None)
    face_out(first_face)


def fringe_and_locks():
    """The fringe, then the locks framing her face: from the temples down
    beside the cheeks, turning in under the jaw (y 0.36)."""
    fringe()
    # Framing the face: from the temples down beside the cheeks to the
    # jaw, the end turning in; a thinner one outside it, a little shorter,
    # its end flicking out.
    for s in (1, -1):
        side = "l" if s > 0 else "r"
        def locks(t, side=side):
            w = smoothstep(0.15, 0.5, t)
            return (("head", 1.0 - w), (f"hair_{side}", w))
        out = lambda p, t, s=s: Vector((s * 0.9, 0.0, 0.45)).normalized()
        # (this one also closes the gap to the long hair behind it)
        tress([on_shell(76 * s, 26, -0.045), Vector((0.405 * s, 0.68, 0.025)), Vector((0.42 * s, 0.54, 0.03)),
               Vector((0.4 * s, 0.4, 0.06)), Vector((0.375 * s, 0.24, 0.09))],
              0.12, 0.045, 1, clear=0.03, tip=0.35, bones=locks, up=out, wrap=1.0, seed=20 + s, reach=0.05, thin=0.1,
              root=0.05)
        tress([on_shell(60 * s, 32, -0.05), Vector((0.385 * s, 0.7, 0.13)), Vector((0.4 * s, 0.54, 0.125)),
               Vector((0.38 * s, 0.41, 0.12)), Vector((0.315 * s, 0.31, 0.155))],
              lambda v: 0.12 - 0.02 * v, 0.055, 3, clear=0.03, tip=0.35, bones=locks, up=out, wrap=1.6,
              seed=30 + s, reach=0.12, end=0.5, thin=0.25)


# The curtain's outline round her back, from the sheet's back and side
# views: its outside's half width, how far behind her middle at the back,
# and at the sides, at each height.
# (Over the shoulders it is as wide as they are, so from the front it shows
# either side of her, outside the sleeves, as the sheet's front view has
# it; its sides are hidden behind her arms from the side.)
CURTAIN = [(0.5, 0.46, -0.46, -0.04), (0.28, 0.5, -0.47, -0.12), (0.02, 0.5, -0.44, -0.16),
           (-0.16, 0.48, -0.41, -0.18)]


def curtain_at(u, y, rows=CURTAIN):
    """On the curtain's outside at `u` round her back (−1 her right side,
    0 the middle of her back, 1 her left side) and height `y`; `rows` its
    outline."""
    if y >= rows[0][0]:
        r = rows[0]
    elif y <= rows[-1][0]:
        r = rows[-1]
    else:
        for r0, r1 in zip(rows, rows[1:]):
            if r1[0] <= y <= r0[0]:
                t = smoothstep(r0[0], r1[0], y)
                r = tuple(lerp(a, b, t) for a, b in zip(r0, r1))
                break
    _, half, back, side = r
    a = u * math.pi / 2
    return Vector((half * math.sin(a), y, side + (back - side) * math.cos(a)))


# How far each strip's point hangs past the partings beside it.
STRIP_POINT = 0.12


def curtain(grooves=14, tips=HAIR_TIPS, outline=CURTAIN):
    """The long hair let down behind her arms and shoulders to the sash
    (`tips`): one slab of hair round her back from one side to the other
    (`outline` its outline), hanging from under the shell, with `grooves`
    grooves down it; low down each strip between them ends in a point
    (the sheet: one smooth mass, splitting into pointed locks at the
    ends)."""
    def bones(v):
        w = smoothstep(0.1, 0.5, v)
        return (("head", 1.0 - w), ("hair_b", 0.6 * w), ("body", 0.4 * w))
    cols, rows = 18 * grooves, 44
    first_face = len(faces)
    outer, inner = [], []
    for i in range(rows + 1):
        v = i / rows
        o_row, i_row = [], []
        for j in range(cols + 1):
            u = -1.0 + 2.0 * j / cols
            # Each strip between grooves ends in a point, the middle of the
            # strip lowest; a strip's length varies a little.
            k = (u + 1.0) / 2.0 * grooves
            f = k - math.floor(k)
            strip = int(min(k, grooves - 1))
            tip = tips + 0.05 * (unlike(strip, 3) - 0.5) - STRIP_POINT * (1 - abs(2 * f - 1))
            # In the middle of her back, the ends no lower than the tails'
            # root (the tails hide them; lower, they showed over the root).
            tip += (1 - smoothstep(0.52, 0.72, abs(u))) * max(0.0, tail_hide() - (tips - STRIP_POINT - 0.025))
            # From under the shell round the back and sides, then down.
            phi = math.copysign(180 - abs(u) * 98, u) if u else 180.0
            first = curtain_at(u, 0.5, outline)
            if v < 0.12:
                # From under the shell's lower edge, down its outside (so it
                # carries on from the hair over her head, no ledge), into
                # the curtain.
                w_ = v / 0.12
                on = on_shell(phi, lerp(30.0, -26.0, w_), lerp(-0.05, 0.0, smoothstep(0.1, 0.6, w_)))
                p = on.lerp(first, smoothstep(0.55, 1.0, w_))
            else:
                y = lerp(0.5, tip + STRIP_POINT * (1 - abs(2 * f - 1)), (v - 0.12) / 0.88)
                y = min(y, 0.5)
                # The last stretch runs down to the strip's point.
                y = lerp(y, tip, smoothstep(0.78, 1.0, v))
                p = curtain_at(u, y, outline)
                # Ends turned in a little.
                p += Vector((-p.x, 0, -(p.z + 0.2))).normalized() * 0.03 * smoothstep(0.8, 1.0, v)
            out = Vector((p.x, 0.0, p.z + 0.2)).normalized()
            g = (0.5 + 0.5 * math.cos(2 * math.pi * k)) ** 0.5
            groove = (1.0 - g) ** 2
            # Finer strands in each strip.
            fine = 0.5 + 0.5 * math.cos(2 * math.pi * FINE * k + 0.8 * math.sin(5 * v + strip))
            groove = max(groove, 0.45 * (1.0 - fine) ** 2)
            p = p + out * ((0.018 * (g - 0.7) + 0.006 * (fine ** 0.6 - 0.6)) * smoothstep(0.03, 0.2, v))
            # Thinning to the points; the side edges rounded off.
            th = 0.065 * (1.0 - smoothstep(0.82, 1.0, v)) + 0.004
            th *= 0.4 + 0.6 * math.sqrt(max(0.0, 1.0 - abs(u) ** 6))
            mix = HAIR_SHADE + (1.0 - HAIR_SHADE) * smoothstep(0.4, 1.0, v)
            a = vert(p, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, bones(v), "head")
            b = vert(p - out * th, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, bones(v), "head")
            GROOVES[a] = 0.8 * groove * smoothstep(0.03, 0.2, v)
            GROOVES[b] = 0.6
            o_row.append(a)
            i_row.append(b)
        outer.append(o_row)
        inner.append(i_row)
    grid(outer, False, None)
    grid([list(reversed(r)) for r in inner], False, None)
    # Close the edges: the sides, the top and the points.
    for side in (0, cols):
        col_o = [r[side] for r in outer]
        col_i = [r[side] for r in inner]
        grid([col_o, col_i] if side else [col_i, col_o], False, None)
    grid([outer[0], inner[0]], False, None)
    grid([inner[-1], outer[-1]], False, None)
    face_out(first_face)


def ribbon(at, axis, bone, k=1.8):
    """A thin red cord round a knot at `at` (the hair gathered along
    `axis`), tied in a bow: a band, two loops and two long ends; `k` times
    the size first drawn (the sheet's bow is as wide as the gathered
    hair)."""
    rb = lambda t: ((bone, 1.0),)
    V = lambda x, y, z: Vector((x, y, z)) * k
    axis = axis.normalized()
    u = Vector((1, 0, 0))
    v = axis.cross(u).normalized()
    band = [at + (u * math.cos(a) + v * math.sin(a)) * 0.045 for a in [2 * math.pi * i / 16 for i in range(17)]]
    clump(band, 0.012, 0.008, clear=0.0, root=0.0, colors=("ribbon", "ribbon"), edge=0.0, bones=rb,
          closed=True, gloss=0.3, up=lambda p, t: (p - at - axis * (p - at).dot(axis)).normalized())
    back = lambda p, t: (-axis + Vector((0, 0.3, 0))).normalized()
    bow = at - axis * 0.03
    for s in (1, -1):
        loop = [bow, bow + V(s * 0.05, 0.04, 0.0), bow + V(s * 0.11, 0.035, -0.005),
                bow + V(s * 0.115, -0.02, -0.005), bow + V(s * 0.045, -0.015, 0.0), bow]
        clump(loop, 0.012 * k, 0.007 * k, clear=0.0, root=0.0, colors=("ribbon", "ribbon"), edge=0.0, bones=rb,
              closed=True, gloss=0.3, up=back)
        clump([bow, bow + V(s * 0.025, -0.07, -0.01), bow + V(s * 0.05, -0.15, -0.02),
               bow + V(s * 0.06, -0.21, -0.015)],
              0.012 * k, 0.006 * k, clear=0.0, root=0.0, point=6.0, colors=("ribbon", "ribbon"), edge=0.0,
              bones=rb, gloss=0.3, up=back)
    clump([bow + axis * 0.012, bow - axis * 0.012], 0.02 * k, 0.016 * k, clear=0.0, root=0.0, point=8.0,
          colors=("ribbon", "ribbon"), edge=0.0, bones=rb, gloss=0.3, up=lambda p, t: Vector((0, 1, 0)))


def hair_ponytail():
    """綁單馬尾 (the sheet's hairdos, front and back): the hair let down,
    and its top layer gathered high on the back of her head, tied with a
    thin red cord in a bow, the gathered lock hanging down the middle of
    her back over the rest, swinging a little to one side."""
    knot = on_shell(180, 30, -0.01)
    fringe_and_locks()
    curtain()
    scalp(knot=knot)
    def tail_bones(t):
        w = smoothstep(0.0, 0.35, t)
        return (("head", 1.0 - w), ("hair_b", w))
    out = (knot - SHELL_C).normalized()
    # The gathered lock: out of the knot and down the middle of her back,
    # lying on the curtain, swinging a little to her left and back.
    def on_curtain(u, y, off):
        return curtain_at(u, y) + Vector((0, 0, -off))
    for k, (du, w, ln) in enumerate(((-0.04, 0.075, 0.1), (0.02, 0.1, 0.0))):
        tress([knot + Vector((du * 0.2, 0.0, 0.0)),
               knot + Vector((du * 0.4, -0.1, -0.08)),
               on_curtain(du + 0.02, 0.5, 0.08),
               on_curtain(du + 0.12, 0.27, 0.075),
               on_curtain(du - 0.02, 0.1 + ln, 0.065),
               on_curtain(du + 0.12, -0.02 + ln, 0.055)],
              w, 0.08, 5 if k else 3, clear=0.02, root=0.15, tip=0.4, bones=tail_bones, end=0.6, thin=0.5,
              flat=0.8, wrap=0.0, reach=0.18, seed=40 + k, n_al=40,
              up=lambda p, t: Vector((0, 0.15, -1)).normalized())
    ribbon(knot + out * 0.035, out, "hair_b")


def twin_hairline(phi):
    """綁雙馬尾's hairline: as the others' in front and at the sides; behind,
    with no long hair let down, the hair comes down to the nape."""
    a = abs(phi)
    if a < 100:
        return hairline(phi)
    return -8.0 - 34.0 * smoothstep(100, 170, a)


# 綁雙馬尾, measured off the sheet's hairdo panel (its own scale: the hair's
# top to the chin, 150 px, is ours 0.81, so 0.0054 a pixel): tied high at
# the sides, red bands; each bunch springs up and out to 1.3 (the ears'
# tips), out to 0.86 at its widest by the eyes, its inner edge falling
# straight from the tie by the head (0.42 to 0.5), down to the sash
# (−0.27), the outer ends flicking out to 0.93. The sheet's panel has no
# ears: ours tie just behind them, and the bunches hang behind her arms.
TWIN_KNOT = (132, 38)
# A bunch fans out from the tie as three masses lying over each other
# (points down each, its width across in front, her left; mirrored):
# the inner falling straight by her head, the middle, and the outer
# springing up and over and down the outside, its end flicking out.
TWIN_MASSES = [
    # inner
    ([((0.4, 0.98, -0.27), 0.14), ((0.47, 0.75, -0.31), 0.2), ((0.5, 0.45, -0.34), 0.24),
      ((0.52, 0.15, -0.36), 0.26), ((0.56, -0.12, -0.36), 0.24), ((0.6, -0.26, -0.36), 0.12)], 5),
    # middle, a little further back
    ([((0.42, 1.1, -0.31), 0.16), ((0.56, 1.0, -0.37), 0.24), ((0.64, 0.74, -0.41), 0.26),
      ((0.66, 0.4, -0.43), 0.26), ((0.64, 0.06, -0.43), 0.28), ((0.65, -0.3, -0.41), 0.16)], 5),
    # outer, over the top
    ([((0.44, 1.2, -0.27), 0.16), ((0.64, 1.22, -0.3), 0.22), ((0.78, 1.02, -0.32), 0.24),
      ((0.8, 0.7, -0.34), 0.24), ((0.76, 0.3, -0.36), 0.22), ((0.88, -0.12, -0.36), 0.12)], 4),
]


def bunch(path, grooves, bones, up, *, depth=0.55, most_depth=0.09, reach=0.14, tip=0.6,
          root=0.1, end=0.72):
    """A mass of hair along `path` ((point, width across) pairs): an oval
    section `depth` times as deep as it is wide (at most `most_depth`
    deep), `up` the way its front faces; `grooves` grooves down it, and at
    the end each strip between them comes to a point of its own, the
    strips' middles reaching furthest (by `reach` of its length). It
    swells from `root`, thins from `end` on; its colour turns to the tips'
    from `tip` on."""
    n_al, cols = 56, 18 * grooves
    pts = curve([Vector(p) for p, _ in path], n_al)
    widths = [w for _, w in path]
    def width(tt):
        u = tt * (len(widths) - 1)
        k = min(int(u), len(widths) - 2)
        return lerp(widths[k], widths[k + 1], smoothstep(0.0, 1.0, u - k))
    def at(tt):
        u = tt * (n_al - 1)
        k = min(int(u), n_al - 2)
        p = pts[k].lerp(pts[k + 1], u - k)
        tan = (pts[min(k + 2, n_al - 1)] - pts[max(k - 1, 0)]).normalized()
        return p, tan
    first_face = len(faces)
    rings = []
    for i in range(n_al):
        v = i / (n_al - 1)
        ring = []
        for j in range(cols):
            a = 2 * math.pi * j / cols
            k = j * grooves / cols
            f = k - math.floor(k)
            tt = v * (1.0 - reach * abs(2 * f - 1))
            p, tan = at(tt)
            n = up(p, tt)
            b = tan.cross(n).normalized()
            n = b.cross(tan).normalized()
            taper = (smoothstep(0.0, root, v) * 0.5 + 0.5) * max(1.0 - smoothstep(end, 1.0, v), 0.0) ** 0.8
            w = max(width(tt) / 2 * taper, 0.003)
            d = max(min(width(tt) / 2 * depth, most_depth) * taper, 0.003)
            g = (0.5 + 0.5 * math.cos(2 * math.pi * k)) ** 0.5
            # Finer strands in each strip.
            fine = 0.5 + 0.5 * math.cos(2 * math.pi * FINE * k + 0.9 * math.sin(4 * v + int(k)))
            bulge = 1.0 + (0.1 * (g - 0.7) + 0.035 * (fine ** 0.6 - 0.6)) * smoothstep(0.05, 0.2, v)
            q = p + (b * (w * math.cos(a)) + n * (d * math.sin(a))) * bulge
            mix = HAIR_SHADE + (1.0 - HAIR_SHADE) * smoothstep(tip, 1.0, v)
            i_v = vert(q, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, bones(v), "head")
            GROOVES[i_v] = max(0.8 * (1.0 - g) ** 2, 0.45 * (1.0 - fine) ** 2) * smoothstep(0.05, 0.2, v)
            ring.append(i_v)
        rings.append(ring)
    grid(rings, True, None)
    for ring, top in ((rings[0], True), (rings[-1], False)):
        c = sum((verts[i][0] for i in ring), Vector()) / cols
        v0 = verts[ring[0]]
        centre = vert(c, v0[1], v0[2], v0[3], HAIR_GLOSS, HAIR_FUZZ, v0[6], "head")
        for j in range(cols):
            a_, b_ = ring[j], ring[(j + 1) % cols]
            faces.append((centre, b_, a_) if top else (centre, a_, b_))
    face_out(first_face)


def hair_twintails():
    """綁雙馬尾 (the sheet's hairdos): all the hair combed up into two bunches
    tied high on either side behind the ears with red bands, each springing
    up and out and falling long to the sash; the fringe and the locks by
    her face as the others'."""
    global SHELL_C, SHELL_R
    # Nothing let down behind: the shell comes in at the back (a hair's
    # depth off the head, not the long hair's), its front as the others'.
    shells = SHELL_C, SHELL_R
    SHELL_C, SHELL_R = Vector((0.0, 0.76, -0.015)), Vector((0.41, 0.42, 0.365))
    try:
        knots = [on_shell(s * TWIN_KNOT[0], TWIN_KNOT[1]) for s in (1, -1)]
        fringe_and_locks()
        scalp(knot=knots, low=twin_hairline, tuck_all=True)
        for s, knot in zip((1, -1), knots):
            twin_bunch(s, knot)
    finally:
        SHELL_C, SHELL_R = shells


def twin_bunch(s, knot):
    """One of 綁雙馬尾's bunches, on her left (`s` 1) or right (−1), tied at
    `knot`."""
    side = "l" if s > 0 else "r"
    def bones(v):
        w = smoothstep(0.0, 0.3, v)
        return (("head", 1.0 - w), (f"hair_{side}", w))
    out = (knot - SHELL_C).normalized()
    axis = (Vector((s * 0.75, 0.45, -0.45)).normalized() + out).normalized()
    tie = knot + axis * 0.035
    front = lambda p, t: Vector((s * 0.25, 0.0, 1.0)).normalized()
    def mirrored(path):
        """`path` on her side, starting in the band."""
        return [(Vector((s * x, y, z)) if i else tie, w) for i, ((x, y, z), w) in enumerate(path)]
    for path, grooves in TWIN_MASSES:
        bunch(mirrored([((0, 0, 0), 0.05)] + path), grooves, bones, front, reach=0.15,
              depth=0.85, most_depth=0.12, end=0.84)
    # The red band round the gathered hair.
    u = (Vector((0, 1, 0)) - axis * axis.y).normalized()
    v = axis.cross(u)
    band = [tie + (u * math.cos(a) + v * math.sin(a)) * 0.05 for a in
            [2 * math.pi * i / 20 for i in range(21)]]
    clump(band, 0.03, 0.016, clear=0.0, root=0.0, colors=("ribbon", "ribbon"), edge=0.0,
          bones=lambda t: (("head", 1.0),), closed=True, gloss=0.35,
          up=lambda p, t: (p - tie - axis * (p - tie).dot(axis)).normalized())


# 公主頭, off the sheet's hairdo panel (its face 102 px across, ours 0.6:
# 0.0059 a pixel): the long hair let down a little longer than the other
# hairdos', to the hips (−0.37), flaring to 0.55 either side at its ends,
# and its top half gathered: a twisted roll from each temple round the
# back of the head (y 0.8 to 0.95) to a round knot in the middle (y 0.81),
# the gathered hair falling from it down the middle of her back over the
# rest, its end the lowest point (a V).
PRINCESS_TIPS = -0.37
PRINCESS_CURTAIN = CURTAIN[:3] + [(-0.16, 0.5, -0.42, -0.18), (-0.4, 0.56, -0.4, -0.2)]
PRINCESS_KNOT = (180, 8)


def swept(path, width, thick, bones, clear=0.02):
    """A section of hair swept back along `path` into a knot: two broad flat
    locks lying on the head, one above the other, crossing over once
    before the knot (a half twist), each `width` across, narrowing into
    it."""
    pts = curve(path, 40)
    for k in (1, -1):
        strand = []
        for i, p in enumerate(pts):
            t = i / (len(pts) - 1)
            tan = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
            out = ediv(p - SHELL_C, emul(SHELL_R, SHELL_R)).normalized()
            side = tan.cross(out).normalized()
            # Above and below the path, crossing over toward the knot.
            a = math.pi * smoothstep(0.45, 0.95, t)
            r = width * 0.5 * (1.0 - 0.5 * t)
            strand.append(p + side * (k * r * math.cos(a)) + out * (0.02 * k * math.sin(a)))
        tress(strand, lambda t: 0.62 * width * (1.0 - 0.35 * t), thick, 3, clear=clear, root=0.4, tip=0.999,
              bones=bones, edge=0.6, flat=0.6, reach=0.01, end=0.93, thin=0.7, seed=60 + k, n_al=36)


def hair_princess():
    """公主頭 (the sheet's hairdos, front and back): long and let down, its
    top half twisted back from either temple into a round knot at the
    back of her head, the gathered hair hanging from it down the middle of
    her back."""
    knot = on_shell(*PRINCESS_KNOT, -0.01)
    fringe_and_locks()
    curtain(tips=PRINCESS_TIPS, outline=PRINCESS_CURTAIN)
    scalp(knot=knot)
    head = lambda t: (("head", 1.0),)
    out = (knot - SHELL_C).normalized()
    # The twisted rolls, from behind the locks by her face round under the
    # ears to the knot.
    for s in (1, -1):
        path = [on_shell(s * 86, 22, -0.015), on_shell(s * 108, 18, 0.03), on_shell(s * 134, 14, 0.045),
                on_shell(s * 160, 10, 0.04), on_shell(s * 176, 8, 0.03)]
        swept(path, 0.13, 0.05, head)
    # The knot: a round ball of hair (0.17 across, as the sheet's), the
    # hair wound round it.
    c = knot + out * 0.06
    sphere(c, Vector((0.08, 0.075, 0.06)), "hair", (("head", 1.0),), gloss=HAIR_GLOSS, zone="head")
    # (each ring round the ball and over its back, the two crossing)
    for tilt in (45.0, -45.0):
        t_ = math.radians(tilt)
        u = Vector((math.cos(t_), math.sin(t_), 0.0))
        v = (out - u * out.dot(u)).normalized()
        ring = [c + (u * math.cos(a) + v * math.sin(a)) * 0.08 for a in [2 * math.pi * i / 20 for i in range(21)]]
        clump(ring, 0.03, 0.025, clear=0.0, root=0.0, closed=True, bones=head, edge=0.6,
              up=lambda p, t: (p - c).normalized())
    # The gathered hair, out of the knot and down the middle of her back,
    # lying on the rest, widening as it falls, its middle lowest (a V).
    def lock_bones(t):
        w = smoothstep(0.0, 0.3, t)
        return (("head", 1.0 - w), ("hair_b", w))
    on = lambda u, y, off: curtain_at(u, y, PRINCESS_CURTAIN) + Vector((0, 0, -off))
    # (the V's point no lower than the tails' root, which hides it; a
    # little higher, as these locks lie further back than the curtain)
    v_lift = max(0.0, tail_hide() + 0.08 - (PRINCESS_TIPS - 0.07))
    for du, w, low in ((-0.18, 0.1, 0.0), (0.18, 0.1, 0.0), (-0.07, 0.1, 0.03), (0.07, 0.1, 0.03),
                       (0.0, 0.09, 0.07)):
        end = PRINCESS_TIPS - low + v_lift
        # (straight down to an end this high, as figure_sheet.py's: the
        # usual way down goes below it and up again)
        y1, y2 = (0.15, -0.15) if end < 0.1 else (lerp(0.45, end, 0.4), lerp(0.45, end, 0.75))
        tress([c + Vector((du * 0.15, -0.04, -0.03)), c + Vector((du * 0.3, -0.12, -0.04)),
               on(du * 0.45, 0.45, 0.06), on(du * 0.75, y1, 0.06), on(du, y2, 0.05), on(du * 0.9, end, 0.04)],
              w, 0.055, 3, clear=0.02, root=0.1, tip=0.4, bones=lock_bones, flat=0.8, wrap=0.0, reach=0.14,
              end=0.65, seed=50 + round(du * 100), n_al=40,
              up=lambda p, t: Vector((0, 0.1, -1)).normalized())


# How far round her head from behind the long hair reaches, degrees.
MANE = 112


def mane(strips=18, tips=None, outline=None):
    """The long hair, one sheet from the parting over the back of her head
    and down behind her shoulders, falling in strips that end in points."""
    tips, outline = tips or HAIR_TIPS, outline or CURTAIN
    c, r = SHELL_C, SHELL_R
    cols, rows, over_head = 14 * strips, 72, 0.45

    def bones(v):
        w = smoothstep(over_head, 0.75, v)
        return (("head", 1.0 - w), ("hair_b", 0.6 * w), ("body", 0.4 * w))
    first_face = len(faces)
    outer, inner = [], []
    paths = []
    for j in range(cols + 1):
        u = -1.0 + 2.0 * j / cols
        k = (u + 1.0) / 2.0 * strips
        f, strip = k - math.floor(k), int(min(k, strips - 1))
        point = 1.0 - abs(2.0 * f - 1.0)
        # Off the parting: further back along it for the middle of her back.
        a = math.radians(lerp(58, 122, (1.0 - abs(u)) ** 0.8))
        q0 = Vector((0.0, math.sin(a), math.cos(a)))
        phi = math.radians(180 - abs(u) * MANE)
        q1 = Vector((math.copysign(math.sin(phi), u), -0.05, math.cos(phi))).normalized()
        ang = q0.angle(q1)
        end = curtain_at(math.copysign(min(1.0, abs(u)), u), 0.5, outline)
        tip = tips + 0.06 * (unlike(strip, 3) - 0.5) - 0.13 * point
        tip += (1 - smoothstep(0.5, 0.7, abs(u))) * max(0.0, tail_hide() - (tips - 0.155))
        pts = []
        for i in range(rows + 1):
            v = i / rows
            if v < over_head:
                t = v / over_head
                q = (q0 * math.sin((1 - t) * ang) + q1 * math.sin(t * ang)) / math.sin(ang)
                p = c + emul(r, q)
                p = p.lerp(Vector((end.x, p.y, end.z)), smoothstep(0.6, 1.0, t))
            else:
                t = (v - over_head) / (1.0 - over_head)
                top = c.y - 0.05 * r.y
                y = lerp(top, tip, t)
                p = curtain_at(u, y, outline)
                p += Vector((-p.x, 0, -(p.z + 0.2))).normalized() * 0.03 * smoothstep(0.75, 1.0, t)
            pts.append(p)
        paths.append((pts, u, f, strip))
    for i in range(rows + 1):
        v = i / rows
        o_row, i_row = [], []
        for pts, u, f, strip in paths:
            p = pts[i]
            low = smoothstep(0.25, 0.6, v)
            out = (p - c).normalized().lerp(Vector((p.x, 0.0, p.z + 0.2)).normalized(), low).normalized()
            g = math.sin(math.pi * f) ** 0.6
            fine = 0.5 + 0.5 * math.cos(2 * math.pi * FINE * f + 0.8 * math.sin(5 * v + strip))
            much = smoothstep(0.02, 0.3, v)
            p = p + out * ((0.014 * (g - 0.7) + 0.005 * (fine ** 0.6 - 0.6)) * much)
            th = 0.06 * (1.0 - smoothstep(0.82, 1.0, v)) + 0.004
            th *= 0.3 + 0.7 * math.sqrt(max(0.0, 1.0 - abs(u) ** 6))
            mix = HAIR_SHADE + (0.5 - HAIR_SHADE) * smoothstep(0.6, 1.0, v)
            a = vert(p, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, bones(v), "head")
            b = vert(p - out * th, "hair", "hairtip", mix, HAIR_GLOSS, HAIR_FUZZ, bones(v), "head")
            GROOVES[a] = max(0.6 * (1.0 - g) ** 2, 0.3 * (1.0 - fine) ** 2) * much
            GROOVES[b] = 0.6
            o_row.append(a)
            i_row.append(b)
        outer.append(o_row)
        inner.append(i_row)
    grid(outer, False, None)
    grid([list(reversed(r_)) for r_ in inner], False, None)
    for side in (0, cols):
        col_o = [r_[side] for r_ in outer]
        col_i = [r_[side] for r_ in inner]
        grid([col_o, col_i] if side else [col_i, col_o], False, None)
    grid([outer[0], inner[0]], False, None)
    grid([inner[-1], outer[-1]], False, None)
    face_out(first_face)


def hair_loose():
    """披髮: let down, tied nowhere (2026-12-23, with the 三視圖's own)."""
    fringe_and_locks()
    mane()
    first = len(verts)
    scalp(grooves=22, low=lambda phi: max(hairline(phi), 12.0), tuck_all=True)
    # Under the long hair, only over the crown in front of it.
    for i in range(first, len(verts)):
        v = verts[i]
        verts[i] = (off_head(v[0] - (v[0] - SHELL_C).normalized() * 0.025, 0.012),) + v[1:]


HAIRDOS = {"ponytail": hair_ponytail, "twintails": hair_twintails, "princess": hair_princess,
           "loose": hair_loose}


def head_proxy():
    pts, polys = [], []
    n = 24
    for i in range(n + 1):
        th = math.pi * i / n
        for j in range(n):
            ph = 2 * math.pi * j / n
            u = Vector((math.sin(th) * math.cos(ph), math.cos(th), math.sin(th) * math.sin(ph)))
            pts.append(head_at(HEAD_C + Vector((HEAD_R.x * u.x, HEAD_R.y * u.y, HEAD_R.z * u.z))))
    for i in range(n):
        for j in range(n):
            a = i * n + j
            b = i * n + (j + 1) % n
            polys.append((a, b, b + n, a + n))
    return pts, polys


AO_REACH, AO_STRENGTH = 0.12, 0.75
RAYS = 48
# Fluff takes light from all round: its shade is never darker than this
# (and where two plumes cross, the vertices just inside the other one, all
# dark, would show as smudges along the seam).
FLUFF_SHADE = 0.62
# Vertices kept lighter than their occlusion: never darker than this.
LIGHT = {}


def occlusion(nrm, others=None):
    """Each vertex's ambient occlusion; `others` (points, triangles) shade
    it too without being written (the figure, under its armbands)."""
    hp, hf = head_proxy()
    pts = [v[0] for v in verts] + hp
    polys = [tuple(f) for f in faces] + [tuple(i + len(verts) for i in f) for f in hf]
    if others:
        base = len(pts)
        pts += others[0]
        polys += [tuple(i + base for i in f) for f in others[1]]
    tree = BVHTree.FromPolygons(pts, polys, all_triangles=False)
    dirs = []
    golden = math.pi * (3 - math.sqrt(5))
    for i in range(RAYS):
        y = 1 - (i + 0.5) / RAYS * 2
        r = math.sqrt(1 - y * y)
        dirs.append(Vector((math.cos(golden * i) * r, y, math.sin(golden * i) * r)))
    out = []
    for i, (v, n) in enumerate(zip(verts, nrm)):
        hit, total = 0.0, 0.0
        for d in dirs:
            c = d.dot(n)
            if c <= 0.05:
                continue
            total += c
            loc, _, _, dist = tree.ray_cast(v[0] + n * 0.003, d, AO_REACH)
            if loc is not None:
                hit += c * (1.0 - dist / AO_REACH)
        ao = max(0.0, 1.0 - AO_STRENGTH * hit / max(total, 1e-6))
        out.append(max(ao, FLUFF_SHADE if v[7] == "tail" else LIGHT.get(i, 0.0)))
    return out


def write_mesh(path, others=None):
    """Write what is built, reshaped (SHAPE) as it goes; `others` are
    already."""
    for i, v in enumerate(verts):
        verts[i] = (reshape(v[0], v[6], v[7]),) + v[1:]
    nrm = normals()
    ao = occlusion(nrm, others)
    for i, n in FACING.items():
        nrm[i], ao[i] = n, 0.95
    zone = None
    with open(path, "w") as f:
        for i, ((p, a, b, t, gloss, fuzz, bones, z), n, o) in enumerate(zip(verts, nrm, ao)):
            if z != zone:
                f.write(f"z {z}\n")
                zone = z
            o *= 1.0 - GROOVE_DARK * GROOVES.get(i, 0.0)
            total = sum(w for _, w in bones) or 1.0
            bs = " ".join(f"{name} {w / total:.3f}" for name, w in bones if w > 1e-4)
            f.write(f"v {p.x:.4f} {p.y:.4f} {p.z:.4f} {n.x:.3f} {n.y:.3f} {n.z:.3f} "
                    f"{a} {b} {t:.3f} {gloss} {fuzz} {o:.3f} {bs}\n")
            if i in WOVEN:
                x, y, half, slot = WOVEN[i]
                f.write(f"w {x:.4f} {y:.3f} {half:.4f} {slot}\n")
        for a, b, c in faces:
            f.write(f"f {a} {b} {c}\n")
    print(f"{path}: {len(verts)} vertices, {len(faces)} triangles")


def fmt(c):
    return "0" if abs(c) < 5e-4 else f"{c:.3f}".rstrip("0").rstrip(".")


def v3(v):
    return "(" + ", ".join(fmt(c) for c in v) + ")"


# Her eyes and blush on the painted head (shares of it), measured off the
# sheet's front view: the eyes' middles 51 px either side of the face's
# (238.5), at y 228, 47 px round; set 0.02 higher, as the app's camera looks
# down 9° and the face, in front, shows lower than the crown.
EYE = "eye: (at: (0.513, -0.105), r: (0.25, 0.25)"
BLUSH = "blush: (at: (0.5, -0.46), r: (0.15, 0.085)"


FACE = ""  # more of its lines
TOP = ""  # more of the model's own


def write_ron(path):
    """human.ron's coats, hair colours and face, with this figure's
    skeleton and only the painted head."""
    here = os.path.dirname(os.path.abspath(__file__))
    src = open(os.path.join(here, "human.ron"), encoding="utf-8").read()
    head_part = src[:src.index("    pivots: {")]
    tail = src[src.index("    gait: ("):]
    for field, value in GAIT.items():
        if f"{field}: " in tail:
            tail = re.sub(rf"\b{field}: [\d.]+", f"{field}: {value}", tail, count=1)
        else:
            tail = tail.replace("neck: 1.0)", f"neck: 1.0, {field}: {value})", 1)
    hc, hr = HEAD_C, HEAD_R
    # On the head's surface: a little nose, a mouth only just raised.
    def front(dy):
        return hc.z + hr.z * math.sqrt(max(0.0, 1 - (dy / hr.y) ** 2))
    def jaw_front(y):
        d = (y - JAW_C.y) / JAW_R.y
        return JAW_C.z + JAW_R.z * math.sqrt(max(0.0, 1 - d * d))
    # (measured off the side view: the nose's tip at y 0.53, 0.296
    # forward, hardly past the cheeks; the mouth 0.12 wide, on the lower
    # face, only just raised)
    nose = Vector((0, 0.532, 0.282))
    mouth = Vector((0, hc.y - 0.205, jaw_front(hc.y - 0.205) - 0.06 + 0.009))
    cheek = Vector((0.16, hc.y - 0.15, hc.z + 0.1))
    # All of it as reshaped (SHAPE): the head grown about the neck.
    k = SHAPE["head"]
    hc, hr = head_at(hc), hr * k
    jaw_c, jaw_r = head_at(JAW_C), JAW_R * k
    nose, mouth, cheek = (head_at(p) for p in (nose, mouth, cheek))
    tail = tail.replace("nose: (0, -0.18, 0.56)", f"nose: {v3(nose - hc)}")
    tail = tail.replace("eye: (at: (0.34, -0.09), r: (0.205, 0.25)",
                        EYE)
    tail = tail.replace("blush: (at: (0.5, -0.4), r: (0.2, 0.12)",
                        BLUSH)
    if FACE:
        tail = tail.replace("        chibi: true,\n", "        chibi: true,\n" + FACE)
    head_part = head_part.replace("bake_cell: 0.025,\n", "bake_cell: 0.008,\n" + TOP)
    out = [head_part, "    pivots: {\n"]
    out += [f'        "{name}": {v3(reshape_pivot(name, p))},\n' for name, p in PIVOTS.items()]
    out.append("    },\n    parents: {\n")
    out += [f'        "{k}": "{v}",\n' for k, v in PARENTS.items()]
    # No soft chin: a jiggle there wobbled her jaw at every step and nod
    # (Roger, 2026-11-30: 「九尾變為人形 下巴就不要抖」); the jaw and mouth
    # are the chin zone by their own `zone`.
    out.append("    },\n    jiggles: [],\n    parts: [\n")
    out.append(f'        (name: "head", bone: "head", shape: Ellipsoid({v3(hr)}), at: {v3(hc)},\n'
               f'            blend: {fmt(0.03 * k)}, color: "skin", fuzz: 0, zone: "head"),\n')
    out.append(f'        (name: "jaw", bone: "head", shape: Ellipsoid({v3(jaw_r)}), at: {v3(jaw_c)},\n'
               f'            blend: {fmt(0.06 * k)}, color: "skin", fuzz: 0, zone: "chin"),\n')
    out.append(f'        (name: "nose", bone: "head", shape: Ellipsoid({v3(Vector((0.022, 0.016, 0.011)) * k)}), '
               f'at: {v3(nose)},\n'
               f'            blend: {fmt(0.015 * k)}, color: "skin", fuzz: 0, zone: "head"),\n')
    out.append(f'        (name: "mouth", bone: "head", shape: Ellipsoid({v3(Vector((0.15, 0.085, 0.06)) * k)}), '
               f'at: {v3(mouth)},\n'
               f'            blend: {fmt(0.03 * k)}, color: "skin", fuzz: 0, zone: "chin"),\n')
    out.append(f'        (name: "cheek", bone: "head", shape: Ellipsoid({v3(Vector((0.12, 0.1, 0.11)) * k)}), '
               f'at: {v3(cheek)},\n'
               f'            blend: {fmt(0.07 * k)}, color: "skin", fuzz: 0, mirror: true, zone: "cheek"),\n')
    out.append("    ],\n")
    # Everything else is made here, as meshes (simplified and packed by
    # build_figure.sh into figure/<name>.mesh.gz, embedded by the app's
    # `skin::human`): the figure in every look, a hairdo's hair only in that
    # hairdo, 紅髮版's armbands only on her coat (白色).
    out.append("    meshes: [\n        (name: \"figure\"),\n")
    if ARMBANDS:
        out.append("        (name: \"armbands\", coats: [\"white\"]),\n")
    out += [f'        (name: "hair_{style}", style: Some("{style}")),\n' for style in HAIRDOS]
    out.append("    ],\n")
    with open(path, "w", encoding="utf-8") as f:
        f.write("".join(out) + tail)
    print(f"{path}: written")


# How she walks (`Gait`) where not as human.ron has it: figure_sheet.py's.
GAIT = {}
ARMBANDS = True


def clothes():
    """What she wears and is, but for her hair, ears and tails."""
    piece(legs)
    piece(hands)
    piece(neck)
    piece(robe)
    piece(borders)
    for s in (1, -1):
        piece(sleeve, s)
    for s in (1, -1):
        piece(cuff, s)
    piece(sash)


def clear():
    for store in (verts, faces, BANDED, WOVEN, ORIENTED, GROOVES, FACING, LIGHT):
        store.clear()


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out = args[0] if args else "."
    os.makedirs(out, exist_ok=True)
    clothes()
    piece(ear, 1)
    piece(ear, -1)
    piece(tails)
    write_mesh(os.path.join(out, "figure.mesh"))
    figure = ([v[0] for v in verts], list(faces))
    if ARMBANDS:
        # 紅髮版's armbands, in a file of their own, shaded by the figure.
        clear()
        piece(armband, 1)
        piece(armband, -1)
        write_mesh(os.path.join(out, "armbands.mesh"), figure)
    # Each hairdo in a file of its own, shaded by the figure and the head.
    # (FIGURE_HAIR=<name>: only that one, while working on it.)
    for style, build in HAIRDOS.items():
        if os.environ.get("FIGURE_HAIR", style) != style:
            continue
        clear()
        build()
        write_mesh(os.path.join(out, f"hair_{style}.mesh"), figure)
    write_ron(os.path.join(out, "human_figure.ron"))


if __name__ == "__main__":
    main()
