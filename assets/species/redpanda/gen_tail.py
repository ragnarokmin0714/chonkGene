# Prints the red panda's tail: python3 gen_tail.py | python3 ../splice.py
# quad.ron (its 「肉肉」 form), or python3 gen_tail.py sheet | python3
# ../splice.py sheet.ron (one-to-one with Roger's concept sheet).
#
# Long and very thick, held out low behind, curving up at the end; rust and
# pale rings, a darker tip (the concept sheet). The sheet's is longer still
# and thicker against its smaller head (about as thick as two thirds of its
# head is wide, longer than its body), its pale bands wider than the rust.
import sys

sys.path.insert(0, "..")
from tailgen import emit, turn_path

SHEET = len(sys.argv) > 1 and sys.argv[1] == "sheet"

if SHEET:
    N = 12
    points = turn_path([0.0, -0.2, -1.0], heading=-118, bend=80, length=1.75, n=N)
    radii = [0.22, 0.29, 0.33, 0.35, 0.36, 0.36, 0.35, 0.34, 0.32, 0.3, 0.27, 0.23, 0.17]
    RINGS = (1, 3, 5, 7, 9)
    # Half a band along the tail, as a share of a segment: the pale bands
    # a little wider than the rust between them (the sheet's), edges firm.
    BAND, SOFT = 0.6, 0.15
    # The dark tip, across: past its thickness.
    TIP = 0.5
else:
    N = 10
    points = turn_path([0.0, -0.25, -0.95], heading=-112, bend=70, length=1.3, n=N)
    radii = [0.2, 0.25, 0.27, 0.28, 0.28, 0.27, 0.26, 0.25, 0.23, 0.2, 0.16]
    RINGS = (1, 3, 5, 7)
    BAND, SOFT = 0.75, 0.25
    TIP = 0.4
names = ["tail"] + [f"tail_{k}" for k in range(2, N)] + ["tail_tip"]


# Pale rings centred on the joints after the segments in RINGS. The
# segments are short and thick: a point on the surface blends three or
# four of them, so a ring marked on one or two came out a thin line under
# the rust of the rest. Every segment marks every ring within two joints of
# it, along its own axis (the chain bends little that far). A mark's radii
# count across as well as along: wide across (1.0, well past the tail's
# thickness), or the surface sits at the band's soft edge.
def mark(k, h):
    # The tip: the last segment and its round end, darker.
    if k == N - 1:
        return f'marks: [(at: (0, {h:.3f}, 0), radii: ({TIP}, {2 * h + 0.2:.3f}, {TIP}), color: "tip", soft: 0.25)]'
    rings = [
        f'(at: (0, {(j - k) * h:.3f}, 0), radii: (1.0, {h * BAND:.3f}, 1.0), color: "ring", soft: {SOFT})'
        for j in RINGS
        if -1 <= j - k <= 2
    ]
    return f"marks: [{', '.join(rings)}]" if rings else ""


emit(points, radii, names, blend=0.1, mark=mark)
