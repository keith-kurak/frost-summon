"""Body parts shared by the characters, as clay pieces in the game's axes."""
import numpy as np
from lib import ellipsoid, tube


def head_pieces(c, w, h, d, nose=1.0, full=0.0):
    def e(cx, cy, cz, rx, ry, rz):
        return ellipsoid((c[0] + cx * w, c[1] + cy * h, c[2] + cz * d), (rx * w, ry * h, rz * d))

    def p(x, y, z):
        return (c[0] + x * w, c[1] + y * h, c[2] + z * d)

    jaw = [(0.12, 0.468, 0.47, 0.0), (-0.05, 0.455, 0.46, -0.01), (-0.18, 0.415, 0.43, -0.03), (-0.3, 0.33, 0.37, -0.07),
           (-0.4, 0.21, 0.28, -0.13), (-0.47, 0.11, 0.17, -0.2), (-0.5, 0.03, 0.05, -0.24)]
    # `full` fills the cheeks and the jaw out toward a rounder face.
    jaw = [(y, a + full * f, b, z) for (y, a, b, z), f in zip(jaw, (0.0, 0.01, 0.03, 0.06, 0.09, 0.08, 0.03))]
    out = [
        e(0, 0.07, 0.04, 0.5, 0.43, 0.5),
        tube([(p(0, y, z), a * w, b * d) for y, a, b, z in jaw], sides=28),
    ]
    for s in (-1, 1):
        out.append(e(s * 0.05 * nose, -0.122, -0.478, 0.04, 0.024, 0.04))
        out.append(ellipsoid(p(s * 0.495, -0.01, 0.07), (0.011, 0.034, 0.02)))
    out.append(tube([(p(0, 0.1, -0.43), 0.03 * w, 0.03 * d), (p(0, -0.03, -0.485), 0.036 * w * nose, 0.035 * d), (p(0, -0.105, -0.525), 0.05 * w * nose, 0.036 * d)], sides=10))
    out.append(e(0, -0.108, -0.528, 0.052 * nose, 0.03, 0.04))
    out.append(e(0, -0.268, -0.425, 0.13, 0.026, 0.06))
    out.append(e(0, -0.305, -0.42, 0.11, 0.028, 0.06))
    return out


def arm_pieces(sx, S, upper, fore, r=(0.05, 0.042, 0.038, 0.027)):
    """An arm that hangs straight down from the shoulder S on side sx."""
    S = np.array(S, float)
    E = S - (0, upper, 0)
    W = E - (0, fore, 0)
    return [
        ellipsoid(S, (r[0] * 1.12, r[0] * 1.12, r[0] * 1.12), seg=14, rings=8),
        tube([(S + (0, 0.02, 0), r[0], r[0]), (S - (0, upper * 0.45, 0), r[0] * 0.98, r[0]), (E, r[1], r[1]), (E - (0, fore * 0.3, 0), r[2] * 1.05, r[2] * 1.05), (W, r[3], r[3] * 0.9)], sides=14),
    ], E, W


def mitten(sx, W, size=1.0):
    """A relaxed hand below the wrist W: the palm faces the body, the thumb forward."""
    W = np.array(W, float)
    k = size
    out = [ellipsoid(W - (0, 0.05 * k, 0), (0.017 * k, 0.055 * k, 0.04 * k), seg=14, rings=8)]
    for i, z in enumerate((-0.027, -0.009, 0.009, 0.027)):
        long = (0.07, 0.08, 0.075, 0.06)[i] * k
        top = W + (0, -0.088 * k, z * k)
        mid = top + (-sx * 0.012 * k, -long * 0.55, 0)
        tip = mid + (-sx * 0.02 * k, -long * 0.45, 0)
        out.append(tube([(top, 0.0095 * k, 0.0095 * k), (mid, 0.0088 * k, 0.0088 * k), (tip, 0.0065 * k, 0.0065 * k)], sides=8))
        out.append(ellipsoid(tip, (0.0065 * k,) * 3, seg=8, rings=5))
    a = W + (0, -0.03 * k, -0.034 * k)
    b = a + (-sx * 0.01 * k, -0.04 * k, -0.022 * k)
    c = b + (-sx * 0.012 * k, -0.03 * k, -0.004 * k)
    out.append(tube([(a, 0.013 * k, 0.013 * k), (b, 0.011 * k, 0.011 * k), (c, 0.008 * k, 0.008 * k)], sides=8))
    out.append(ellipsoid(c, (0.008 * k,) * 3, seg=8, rings=5))
    return out


def skull_z(c, w, h, d, x, y):
    """The front of the head at (x, y) from its centre, in metres."""
    best = c[2]
    for cy, cz, rx, ry, rz in ((0.07, 0.04, 0.5, 0.43, 0.5), (-0.1, -0.06, 0.44, 0.3, 0.42)):
        k = 1 - (x / (rx * w)) ** 2 - ((y - cy * h) / (ry * h)) ** 2
        if k > 0:
            best = min(best, c[2] + cz * d - rz * d * k ** 0.5)
    return best
