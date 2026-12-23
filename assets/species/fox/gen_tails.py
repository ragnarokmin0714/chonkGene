# Prints the fox's nine tails for quad.ron: `python3 gen_tails.py | python3
# ../splice.py quad.ron`; for her human form, `python3 gen_tails.py human |
# python3 ../splice.py human.ron` (the same plumes a little smaller, from
# the small of her back, the fan a little narrower so the outer ones stay
# off the floor); for her one-to-one form, `python3 gen_tails.py sheet |
# python3 ../splice.py sheet.ron` (Roger's pictures 平常 and 施法狀態: the
# plumes much longer and fuller; standing, fanned out wide to the sides as
# in his 三視圖, the outer ones level, bending up only at the tips, so
# sitting they draw in to a bouquet, `Gait::sit_gather`; white but for a
# tint over the outer third, as in 平常: casting, the shader burns them
# gold and red, as in 施法狀態, mesh.wgsl `flame_tails`).
#
# Nine fat plumes opening behind her like the petals of a lotus, as in
# Roger's picture of her parts (PLAN §8, twenty-second pass, item 3,
# 「3D示意與局部拆解圖」: 九尾巴（分件）): each a plump teardrop of fluff,
# narrow where it leaves the round puff at her tail root, fullest a little
# under half way (near the width of her head) and drawn to a point that
# flicks up like a flame's; the top ones upright, the outer ones lying out
# sideways, all leaning back, packed close so they overlap as petals do;
# flattened a little, as a brush of fur is; the centre line an S.
#
# The centre line is sampled into round cones whose radii meet and which
# carry on in the same direction, so a plume is one smooth surface; they
# blend only a hair, widely only at the root. Five bones a tail, three
# cones each (MAX_BONES is 64: ten for the body, 45 for the tails), so a
# wave can run down it with some follow-through.
# White at the root, through the middle colour, to the tip colour.
import math


def norm(v):
    l = math.sqrt(sum(c * c for c in v))
    return [c / l for c in v]


def add(a, b, k=1.0):
    return [x + y * k for x, y in zip(a, b)]


def f(v):
    return "(" + ", ".join((f"{c:.3f}".rstrip("0").rstrip(".") if abs(c) >= 5e-4 else "0") for c in v) + ")"


import sys

# The fan for each form: where the nine meet, how long and fat the plumes
# are against the beast form's, how wide the fan opens either side of
# upright (degrees). figure_blend.py builds her whole-figure tails along
# the same lines, from her own root (`line`, `radius`).
PRESETS = {
    "quad": dict(base=(0.0, 0.1, -0.88), length=1.9, wide=1.0, spread=112.0),
    "human": dict(base=(0.0, -0.3, -0.3), length=1.55, wide=0.8, spread=96.0),
}

# Her one-to-one form's, drawn instead of worked out: each plume's middle
# line as measured on the front and side views of his 三視圖 (2026-12-23),
# from the root through four places to the tip, on her left side (x > 0;
# the other side mirrored), lowest pair first, the ninth upright in the
# middle, its tip over to one side.
SHEET_ROOT = (0.0, 0.26, -0.82)
SHEET = [
    [(0.55, -0.05, -1.05), (1.12, -0.42, -1.4), (1.62, -0.5, -1.75), (1.9, -0.36, -1.95), (2.0, -0.08, -2.05)],
    [(0.62, 0.28, -1.1), (1.24, 0.12, -1.5), (1.74, 0.1, -1.85), (2.04, 0.28, -2.05), (2.14, 0.62, -2.15)],
    [(0.52, 0.52, -1.1), (1.0, 0.62, -1.5), (1.36, 0.8, -1.85), (1.52, 1.08, -2.05), (1.5, 1.44, -2.2)],
    [(0.32, 0.72, -1.08), (0.66, 1.02, -1.4), (0.92, 1.3, -1.7), (0.98, 1.58, -1.9), (0.86, 1.92, -2.05)],
]
SHEET_MIDDLE = [(0.0, 0.76, -1.02), (-0.04, 1.2, -1.25), (-0.02, 1.62, -1.45), (0.1, 1.96, -1.62), (0.36, 2.24, -1.8)]
BONES = 5
PER = 3  # cones to a bone
CONES = BONES * PER
SEG = ["", "_b", "_c", "_d", "_tip"]
FLAT = 1.2


def radius(s, wide=1.0):
    """A plume's half-width a fraction `s` of the way out: a narrow root
    swelling quickly to its fullest at 0.42, then easing in to a point."""
    if s < 0.42:
        return wide * (0.1 + 0.33 * math.sin(0.5 * math.pi * s / 0.42) ** 0.9)
    return wide * (0.03 + 0.4 * max(0.0, math.cos(0.5 * math.pi * (s - 0.42) / 0.58)) ** 1.25)


def bend(s, curl=1.0):
    """How the centre line turns toward upright (+) or away (-), and up,
    per unit length, a fraction `s` of the way out: the S, out and down
    from the root, back up through the middle (times `curl`), the tip
    flicking up."""
    if s < 0.3:
        return -0.8, 0.1
    if s < 0.72:
        return 0.6 * curl, 0.0
    return 2.2, 0.3


def line(i, base, length, spread, steps=CONES, lean=1.0, fan=1.15, trail=0.0, curl=1.0):
    """Tail `i`'s centre line (0 out to her right … 8 her left) in `steps`
    equal steps, root to point: (start, direction, step length, s at the
    start, s at the end) for each step. `lean` > 1 sets the plumes off
    further back from her; `fan` < 1.15 opens them less to the sides,
    `trail` > 0 sweeps the outer ones back behind her instead."""
    th = math.radians(-spread + i * 2 * spread / 8)
    # Upright ones the longest, the outer a little shorter; no two alike.
    size = (1.0 - 0.06 * abs(math.sin(th))) * (1.0 + 0.05 * math.sin(i * 2.3))
    # The outer ones droop only a little (the shadow leaves tails out
    # however low they hang: mesh.rs, `shadow_of`).
    d = norm([fan * math.sin(th), 0.45 + 0.9 * math.cos(th), -lean - trail * abs(math.sin(th))])
    # The way it curls: across itself in the fan, toward upright (up for
    # the outer ones, in for the top ones; turning toward its own way out
    # would not turn it at all), and a little back.
    sgn = 1.0 if th >= 0.0 else -1.0
    out = norm([-sgn * math.cos(th), abs(math.sin(th)), -0.3])
    p = list(base)
    step = length * size / steps
    for k in range(steps):
        s0, s1 = k / steps, (k + 1) / steps
        # Turn half before and half after the step (midpoint rule), so the
        # cones meet at the same angle on both sides of each joint.
        o, up = bend((s0 + s1) / 2, curl)
        d = norm(add(add(d, out, o * step * 0.5), [0, 1, 0], up * step * 0.5))
        yield p, d, step, s0, s1
        p = add(p, [x * step for x in d])
        d = norm(add(add(d, out, o * step * 0.5), [0, 1, 0], up * step * 0.5))


def drawn(places, steps=CONES):
    """As `line`, along a smooth curve through `places`, in `steps` equal
    steps."""
    pts = [places[0]] + list(places) + [add(places[-1], [a - b for a, b in zip(places[-1], places[-2])])]
    curve = []
    for a, b, c, d in zip(pts, pts[1:], pts[2:], pts[3:]):
        for j in range(40):
            t = j / 40
            curve.append([
                0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - w) * t * t + (3 * q - p - 3 * r + w) * t ** 3)
                for p, q, r, w in zip(a, b, c, d)
            ])
    curve.append(list(places[-1]))
    along = [0.0]
    for a, b in zip(curve, curve[1:]):
        along.append(along[-1] + math.dist(a, b))
    at = []
    for k in range(steps + 1):
        want = along[-1] * k / steps
        j = next((j for j in range(1, len(along)) if along[j] >= want - 1e-9), len(along) - 1)
        t = (want - along[j - 1]) / max(1e-9, along[j] - along[j - 1])
        at.append([a + (b - a) * t for a, b in zip(curve[j - 1], curve[j])])
    for k, (a, b) in enumerate(zip(at, at[1:])):
        yield a, norm([y - x for x, y in zip(a, b)]), math.dist(a, b), k / steps, (k + 1) / steps


def sheet_line(i):
    """Tail `i` (0 the lowest out to her right … 8 her left) of her
    one-to-one form."""
    if i == 4:
        return drawn([SHEET_ROOT] + SHEET_MIDDLE)
    side, pair = (-1, i) if i < 4 else (1, 8 - i)
    # No two quite alike, nor the two sides.
    off = 0.04 * math.sin(i * 2.3)
    return drawn([SHEET_ROOT] + [(side * x, y + off * k / 4, z) for k, (x, y, z) in enumerate(SHEET[pair])])


def sheet_radius(s):
    """Slimmer than the other forms' plumes, fullest half way out, drawn to
    a fine point (his 三視圖)."""
    if s < 0.5:
        return 0.11 + 0.23 * math.sin(math.pi * s) ** 1.2
    return 0.016 + 0.324 * max(0.0, math.cos(math.pi * (s - 0.5))) ** 1.15


def ron(lines, radius, tinted=False):
    """The nine plumes (`lines(i)`: the middle line of tail `i`; `radius`:
    how fat it is along it) as round cones for a model file, and their
    lowest point; `tinted`: white but for the outer third, the middle
    colour there and the tip colour over the last part (the one-to-one
    form)."""
    pivots, parents, parts = [], [], []
    lowest = 0.0
    reach = [0.0, 0.0, 0.0]
    for i in range(9):
        names = [f"tail{i + 1}{s}" for s in SEG]
        for k, (p, d, step, s0, s1) in enumerate(lines(i)):
            bone = names[k // PER]
            if k % PER == 0:
                pivots.append(f'        "{bone}": {f(p)},')
                parents.append(f'        "{bone}": "{"hips" if k == 0 else names[k // PER - 1]}",')
            g = -math.degrees(math.asin(max(-1, min(1, d[0]))))
            a = math.degrees(math.atan2(d[2], d[1]))
            # One soft gradient up the plume: the middle colour from past half
            # way, the tip colour over the last part (big soft spots, no bands).
            marks = ""
            if tinted:
                # Each cone takes its own marks (they hardly blend), so the
                # colour climbs cone by cone: fading in over one (a mark
                # centred past its end), full over the next ones.
                full = f"(at: (0, {step / 2:.3f}, 0), radii: (1.0, 0.8, 1.0), color: \"{{}}\", soft: 0.3)"
                fade = f"(at: (0, {step * 1.6:.3f}, 0), radii: (1.0, {step * 1.3:.3f}, 1.0), color: \"{{}}\", soft: 0.9)"
                m = []
                if k == 8:
                    m = [fade.format("tailmid")]
                elif k in (9, 10):
                    m = [full.format("tailmid")]
                elif k == 11:
                    m = [full.format("tailmid"), fade.format("tailtip")]
                elif k >= 12:
                    m = [full.format("tailtip")]
                if m:
                    marks = ",\n            marks: [" + ",\n                ".join(m) + "]"
            elif k == CONES // 2 + 1:
                marks = f',\n            marks: [(at: (0, {step:.3f}, 0), radii: (0.5, 0.45, 0.5), color: "tailmid", soft: 0.9)]'
            if k == CONES - 3:
                marks = f',\n            marks: [(at: (0, 0, 0), radii: (0.45, 0.4, 0.45), color: "tailmid", soft: 0.9)]'
            if k == CONES - 1:
                marks = (
                    f',\n            marks: [(at: (0, 0, 0), radii: (0.35, 0.3, 0.35), color: "tailmid", soft: 0.9),'
                    f'\n                (at: (0, {step:.3f}, 0), radii: (0.3, {step * 1.6:.3f}, 0.3), color: "tailtip", soft: 0.7)]'
                )
            name = bone if k % PER == 0 else f"{bone}_{k % PER + 1}"
            # Finer fur on the slim ones: the full grain mottled their shade.
            fuzz = "fuzz: 0.45, " if tinted else ""
            parts.append(
                f'        (name: "{name}", bone: "{bone}", shape: Cone(r1: {radius(s0):.3f}, r2: {radius(s1):.3f}, h: {step:.3f}, flat: {FLAT}), at: {f(p)},\n'
                f'            rot: {f([a, 0, g])}, blend: {0.1 if k == 0 else 0.02}, color: "fur", {fuzz}zone: "bottom"{marks}),'
            )
            end = add(p, [x * step for x in d])
            lowest = min(lowest, end[1] - radius(s1))
            for a in range(3):
                reach[a] = max(reach[a], abs(end[a]) + radius(s1))
    if tinted:
        print(f"reach of the tails: x {reach[0]:.3f} y {reach[1]:.3f} z {reach[2]:.3f}", file=sys.stderr)
    return pivots, parents, parts, lowest


if __name__ == "__main__":
    if sys.argv[1:] == ["sheet"]:
        pivots, parents, parts, lowest = ron(sheet_line, sheet_radius, tinted=True)
    else:
        p = PRESETS["human" if sys.argv[1:] == ["human"] else "quad"]
        pivots, parents, parts, lowest = ron(
            lambda i: line(i, p["base"], p["length"], p["spread"]), lambda s: radius(s, p["wide"])
        )
    print(f"lowest point of the tails: y {lowest:.3f}", file=sys.stderr)
    print("PIVOTS")
    print("\n".join(pivots))
    print("PARENTS")
    print("\n".join(parents))
    print("PARTS")
    print("\n".join(parts))
