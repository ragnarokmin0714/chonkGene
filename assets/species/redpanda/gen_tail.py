# Prints the red panda's tail for quad.ron: python3 gen_tail.py | python3
# ../splice.py quad.ron
#
# Long (about as long as its body) and very thick, held out low behind,
# curving up at the end; rust and pale rings, a darker tip (Roger's concept
# sheet).
import sys

sys.path.insert(0, "..")
from tailgen import emit, turn_path

N = 10
points = turn_path([0.0, -0.25, -0.95], heading=-112, bend=70, length=1.3, n=N)
names = ["tail"] + [f"tail_{k}" for k in range(2, N)] + ["tail_tip"]
radii = [0.2, 0.25, 0.27, 0.28, 0.28, 0.27, 0.26, 0.25, 0.23, 0.2, 0.16]


# Pale rings centred on the joints after segments 0, 2, 4 and 6. The
# segments are short (0.13) and thick (0.27): a point on the surface blends
# three or four of them, so a ring marked on one or two came out a thin
# line under the rust of the rest. Every segment marks every ring within
# two joints of it, along its own axis (the chain bends little that far).
# A mark's radii count across as well as along: wide across (1.0, well
# past the tail's 0.28), or the surface sits at the band's soft edge.
RINGS = (1, 3, 5, 7)


def mark(k, h):
    # The tip: the last segment and its round end, darker.
    if k == N - 1:
        return f'marks: [(at: (0, {h:.3f}, 0), radii: (0.4, {2 * h + 0.2:.3f}, 0.4), color: "tip", soft: 0.25)]'
    rings = [
        f'(at: (0, {(j - k) * h:.3f}, 0), radii: (1.0, {h * 0.75:.3f}, 1.0), color: "ring", soft: 0.25)'
        for j in RINGS
        if -1 <= j - k <= 2
    ]
    return f"marks: [{', '.join(rings)}]" if rings else ""


emit(points, radii, names, blend=0.1, mark=mark)
