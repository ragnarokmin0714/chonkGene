# Prints the sand cat's tail for quad.ron: python3 gen_tail.py | python3
# ../splice.py quad.ron
#
# A thick, bushy tail held low behind it, back and a little down, then
# curving up at the end; two dark rings and a black tip, as the real ones
# have, and fainter tabby rings between (Roger's concept sheet, the
# thirty-second pass).
import sys

sys.path.insert(0, "..")
from tailgen import emit, turn_path

N = 8
points = turn_path([0.0, -0.27, -0.95], heading=-118, bend=80, length=0.95, n=N)
names = ["tail"] + [f"tail_{k}" for k in range(2, N)] + ["tail_tip"]
radii = [0.145] * (N - 1) + [0.14, 0.125]


def mark(k, h):
    # The black tip: the last segment and its round end, from halfway
    # along the one before.
    if k == N - 1:
        return f'marks: [(at: (0, {h:.3f}, 0), radii: (0.3, {2 * h + 0.2:.3f}, 0.3), color: "tip", soft: 0.2)]'
    if k == N - 2:
        return f'marks: [(at: (0, {h:.3f}, 0), radii: (0.3, {h / 2:.3f}, 0.3), color: "tip", soft: 0.3)]'
    if k in (2, 4):
        return f'marks: [(at: (0, {h / 2:.3f}, 0), radii: (0.3, 0.045, 0.3), color: "tip", soft: 0.45)]'
    if k in (0, 1, 3, 5):
        return f'marks: [(at: (0, {h / 2:.3f}, 0), radii: (0.3, 0.035, 0.3), color: "stripe", soft: 0.45)]'
    return ""


emit(points, radii, names, blend=0.1, mark=mark)
