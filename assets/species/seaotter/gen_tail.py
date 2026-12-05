# Prints the sea otter's tail: python3 gen_tail.py | python3 ../splice.py
# quad.ron.
#
# Thick at the root and tapering, held out straight behind, a little low
# (Roger's concept sheet: a short, flat, dark rudder of a tail, about a
# third of its body's length; ours rounder, the cast's chubby style).
import sys

sys.path.insert(0, "..")
from tailgen import emit, turn_path

N = 8
points = turn_path([0.0, -0.32, -1.02], heading=-98, bend=12, length=0.95, n=N)
radii = [0.22, 0.22, 0.21, 0.2, 0.18, 0.16, 0.14, 0.12, 0.09]
names = ["tail"] + [f"tail_{k}" for k in range(2, N)] + ["tail_tip"]
emit(points, radii, names, blend=0.1)
