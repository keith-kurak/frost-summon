"""The Frost Maiden: builds art/maiden.glb. Run: blender -b --python maiden.py -- <out.glb> [preview dir]"""
import sys, os, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import bpy
from lib import *
from parts import head_pieces, arm_pieces, mitten, skull_z
from donor import donor_body, slim_neck
from face import sculpted_head, eyeball, lid_patch, tuck_nape

args = sys.argv[sys.argv.index("--") + 1:]
reset()

HEAD = np.array((0.0, 1.75, 0.0))
HW, HH, HD = 0.19, 0.265, 0.22
# The shoulder joints are the body's own sockets (see donor_body).
SH = (0.136, 1.493, 0.04)
UPPER, FORE = 0.31, 0.28
SPAN = 0.34
LOCKS = 7

# ------------------------------------------------------------ head
# The head comes first: the face paint, the eyes and the lids follow its features.
head, marks = sculpted_head("head", HEAD, HW, HH, HD, eye_open=1.42, eye_wide=1.1, soften=0.7, nose=0.9, nose_wide=0.85, lips=1.6, smooth=3)
tuck_nape(head)

# ------------------------------------------------------------ texture
at = Atlas(2048)
at.rect("face", 0, 0.5, 0.5, 1)
at.rect("front", 0.5, 0.5, 0.75, 1)
at.rect("back", 0.75, 0.5, 1, 1)
at.rect("lock", 0, 0, 0.25, 0.5)
at.rect("hair", 0.25, 0.25, 0.5, 0.5)
at.rect("veil", 0.25, 0, 0.5, 0.25)
at.rect("eye", 0.5, 0.25, 0.625, 0.375)
for i, n in enumerate(("skin", "cuff", "lid", "silver", "nail", "pale", "mouth")):
    at.rect(n, 0.5 + 0.125 * (i % 4), 0.125 * (i // 4), 0.625 + 0.125 * (i % 4), 0.125 + 0.125 * (i // 4))
SKIN, SHADE = "#bfc6f6", "#8f97dc"
face = dict(skin=SKIN, shade=SHADE, blush="#b7a6ee", lip="#6f8ae6", lip_dark="#34459c", iris="#58a8f4", iris_dark="#1c2a8a",
            lash="#161c58", brow="#1c2a8a", lid="#8a78dc", eye=(0.039, 0.011, 0.019, 0.0088), slant=0.2, gaze=(0.3, -0.12), sweep=0.7, brow_y=0.038, nose_y=-0.03,
            mouth_y=-0.0725, mouth_w=0.027, brow_lift=0.004, brow_w=0.0036)
mx, my, mz, mhw, mhh = marks["eye"]
face.update(eye=(mx - HEAD[0], my - HEAD[1], mhw, mhh), brow_y=my - HEAD[1] + mhh + 0.017,
            upper=[(x - HEAD[0], y - HEAD[1]) for x, y in marks["upper"]], lower=[(x - HEAD[0], y - HEAD[1]) for x, y in marks["lower"]])
paint_face(at, "face", SPAN, face)
paint_eye(at, "eye", face, size=0.5)
v, S, T = at.grid("skin"); v[...] = hexc(SKIN)
v, S, T = at.grid("pale"); v[...] = hexc("#e9f2ff")
# Her lips parted to blow: a dark, flat opening between them.
v, S, T = at.grid("mouth")
R = np.sqrt((S - 0.5) ** 2 + (T - 0.5) ** 2) * 2
v[...] = hexc("#10153a")
blend(v, hexc(face["lip_dark"]), np.clip((R - 0.45) / 0.5, 0, 1))
v, S, T = at.grid("nail"); v[...] = hexc("#e4ebff")
v, S, T = at.grid("cuff"); v[...] = hexc("#c890e8"); blend(v, hexc("#f0d8ff"), soft(np.abs(T - 0.5) - 0.42, 0.02) * -1 + 1)
v, S, T = at.grid("silver"); v[...] = hexc("#d5dcff"); blend(v, hexc("#8f9ad0"), np.clip(0.5 - T, 0, 1))
v, S, T = at.grid("lid"); v[...] = hexc("#8a78dc"); blend(v, hexc(SKIN), np.clip((T - 0.55) / 0.3, 0, 1)); blend(v, hexc("#161c58"), soft(np.abs(T - 0.3) - 0.07, 0.03))
paint_hair(at, "hair", "#2a4fd0", "#5f86f0", "#14247a", seed=5)
paint_hair(at, "lock", "#2a4fd0", "#5f86f0", "#14247a", seed=7, bands=[(0.22, 0.022), (0.3, 0.012), (0.5, 0.022), (0.58, 0.012), (0.8, 0.02)], band_colour="#d5dcff")
v, S, T = at.grid("veil")
v[...] = hexc("#e9f2ff")
blend(v, hexc("#9fb6ee"), np.clip((0.55 - T) / 0.5, 0, 1))
blend(v, hexc("#3f63d8"), np.clip((0.16 - T) / 0.12, 0, 1))
fold = 0.5 + 0.5 * np.cos(S * 2 * math.pi * 10)
blend(v, hexc("#8fa2dc"), (1 - fold) ** 2 * 0.5 * np.clip(1.1 - T, 0, 1))
for k in range(20):
    cx, cy = (k + 0.5) / 20, 0.2 + 0.05 * (k % 2)
    for ang in (0, 60, 120):
        dx, dy = math.cos(math.radians(ang)) * 0.012, math.sin(math.radians(ang)) * 0.024
        d, _ = sd_segment(S, T, cx - dx, cy - dy, cx + dx, cy + dy)
        blend(v, hexc("#f4fbff"), soft(d - 0.0015, 0.002))
blend(v, hexc("#c9d2f4"), soft(np.abs(T - 0.975) - 0.02, 0.005))
# The body, front and back: skin with a chest wrap and a hip wrap.
FX0, FX1, FY0, FY1 = -0.27, 0.27, 0.82, 1.72
def dress(X, Y, front):
    """How far inside the bodice a point of the body is, in metres: it runs from the
    chest to the hips, with two straps. Positive is cloth."""
    top = 1.475 - (0.03 * np.exp(-(X / 0.03) ** 2) if front else 0.0)
    body = np.minimum(top - Y, Y - 0.86)
    # The straps run straight up and over the shoulders.
    strap = np.minimum(0.026 - np.abs(np.abs(X) - 0.088), Y - 1.3)
    # The top edge drops toward the armpit, so the cloth stays off the arm.
    side = 0.112 + 0.06 * np.clip((1.475 - Y) / 0.13, 0, 1) ** 0.6 - np.abs(X)
    return np.maximum(np.minimum(body, side), strap)
def belt(X, Y, front):
    return 0.022 - np.abs(Y - 1.165 + (0.02 * np.exp(-(X / 0.08) ** 2) if front else 0.0))
for name in ("front", "back"):
    v, S, T = at.grid(name)
    X, Y = FX0 + (FX1 - FX0) * S, FY0 + (FY1 - FY0) * T
    front = name == "front"
    pale, line, silver = hexc("#e9f2ff"), hexc("#7f9ae8"), hexc("#c9d2f4")
    # The whole rect is cloth: the bodice is its own piece, cut along dress() = 0.
    v[...] = pale
    blend(v, hexc("#b9c6ee"), np.clip((np.abs(X) - 0.06) / 0.1, 0, 1) * 0.6)
    cloth = dress(X, Y, front)
    blend(v, line, soft(np.abs(cloth - 0.01) - 0.002, 0.002))
    blend(v, silver, soft(-(0.006 - cloth), 0.002) * 0.8)
    # Soft folds under the chest and down the sides.
    blend(v, hexc("#aab8e6"), soft(np.abs(Y - 1.345) - 0.012, 0.03) * 0.35 * (np.abs(X) < 0.14) * front)
    for k in range(-3, 4):
        d, _ = sd_segment(X, Y, k * 0.036, 1.33, k * 0.028, 1.2)
        blend(v, hexc("#b4c1ea"), soft(d - 0.003, 0.008) * 0.28)
    if front:
        blend(v, line, soft(np.abs(X) - 0.002, 0.002) * soft(-(cloth - 0.02), 0.003) * 0.7 * (Y < 1.45))
        for y in np.arange(1.24, 1.42, 0.035):
            d, _ = sd_segment(X, Y, -0.02, y + 0.012, 0.0, y)
            d2, _ = sd_segment(X, Y, 0.02, y + 0.012, 0.0, y)
            blend(v, line, soft(np.minimum(d, d2) - 0.002, 0.002) * 0.8)
    b = belt(X, Y, front)
    blend(v, silver, soft(-b, 0.003))
    blend(v, hexc("#f4f8ff"), soft(np.abs(b - 0.013) - 0.003, 0.003) * 0.7)
    blend(v, line, soft(np.abs(b - 0.004) - 0.002, 0.002) * soft(-b, 0.003))
    if front:
        blend(v, hexc("#58a8f4"), soft(sd_ellipse(X, Y, 0, 1.145, 0.016, 0.02), 0.003))
        blend(v, hexc("#1c2a8a"), soft(np.abs(sd_ellipse(X, Y, 0, 1.145, 0.016, 0.02)) - 0.0015, 0.002))
        blend(v, hexc("#e9f2ff"), soft(sd_ellipse(X, Y, -0.004, 1.152, 0.005, 0.006), 0.003))
img = at.image("maiden")
mat = material("maiden", img, rough=0.6)

# ------------------------------------------------------------ rig
rig = Rig()
rig.bone("root", (0, 0, 0), (0, 0.2, 0), None, 0.3)
rig.bone("hips", (0, 0.92, 0), (0, 1.08, 0), "root", 0.16)
rig.bone("spine", (0, 1.08, 0), (0, 1.3, 0), "hips", 0.14)
rig.bone("chest", (0, 1.3, 0), (0, 1.54, 0), "spine", 0.16)
rig.bone("neck", (0, 1.56, 0), (0, 1.64, 0), "chest", 0.055)
rig.bone("head", (0, 1.64, 0), (0, 1.9, 0), "neck", 0.12)
skin = [tube([((0, 0.86, 0), 0.13, 0.1), ((0, 0.96, 0), 0.17, 0.115), ((0, 1.08, 0), 0.14, 0.095), ((0, 1.2, 0), 0.117, 0.082), ((0, 1.33, 0), 0.14, 0.094),
              ((0, 1.43, -0.006), 0.156, 0.1), ((0, 1.5, 0), 0.165, 0.088), ((0, 1.545, 0), 0.15, 0.072), ((0, 1.58, 0), 0.06, 0.055), ((0, 1.62, 0), 0.043, 0.043), ((0, 1.7, -0.005), 0.04, 0.042)], sides=24)]
for sx in (-1, 1):
    skin.append(ellipsoid((sx * 0.072, 1.415, -0.07), (0.064, 0.058, 0.058)))
    skin.append(tube([((sx * 0.085, 0.95, 0), 0.086, 0.095), ((sx * 0.085, 0.72, 0), 0.074, 0.08), ((sx * 0.08, 0.5, -0.004), 0.05, 0.054), ((sx * 0.078, 0.37, 0.012), 0.053, 0.058),
                      ((sx * 0.075, 0.1, 0.006), 0.032, 0.036), ((sx * 0.075, 0.03, 0), 0.034, 0.04)], sides=16))
    skin.append(ellipsoid((sx * 0.075, 0.04, -0.075), (0.045, 0.04, 0.125)))
    rig.bone(f"leg-{'l' if sx < 0 else 'r'}", (sx * 0.085, 0.93, 0), (sx * 0.08, 0.5, 0), "hips", 0.09, sx)
    rig.bone(f"knee-{'l' if sx < 0 else 'r'}", (sx * 0.08, 0.5, 0), (sx * 0.075, 0.08, 0), f"leg-{'l' if sx < 0 else 'r'}", 0.07, sx)
parts, loose = [], []
for side, sx in (("l", -1), ("r", 1)):
    S = np.array((sx * SH[0], SH[1], SH[2]))
    arm, E, W = arm_pieces(sx, S, UPPER, FORE, r=(0.046, 0.037, 0.035, 0.025))
    cuff = tube([(W + (0, 0.1, 0), 0.031, 0.03), (W + (0, 0.085, 0), 0.036, 0.035), (W + (0, 0.02, 0), 0.031, 0.029), (W + (0, 0.008, 0), 0.027, 0.025)], sides=10)
    turn = 45 * sx
    pieces = arm + [cuff]
    # The collar: from the top of the breastbone out to the shoulder joint.
    rig.bone(f"col-{side}", (sx * 0.02, S[1] + 0.015, -0.05), S, "chest", 0.05, sx)
    rig.bone(f"sh-{side}", S, E, f"col-{side}", 0.055, sx)
    rig.bone(f"el-{side}", E, W, f"sh-{side}", 0.045, sx)
    rig.bone(f"hand-{side}", W, W - (0, 0.1, 0), f"el-{side}", 0.05, sx)
    arm_bones = [f"sh-{side}", f"el-{side}", f"hand-{side}"]
    if side == "r":
        hand = mitten(sx, W, 0.9)
        pieces += hand
        loose.append((join(hand), "clay", "hand-r", "skin"))
    else:
        # The left hand snaps its fingers: a palm with pads, and fingers that
        # bend at three joints.
        palm = [ellipsoid(W - (0, 0.05, 0), (0.04, 0.052, 0.0175), seg=16, rings=10),
                ellipsoid(W - (-0.024, 0.04, 0.012), (0.02, 0.032, 0.015), seg=12, rings=8),
                ellipsoid(W - (0.02, 0.045, 0.008), (0.017, 0.035, 0.012), seg=12, rings=8),
                ellipsoid(W + (0, 0.002, 0), (0.027, 0.027, 0.0245), seg=14, rings=10),
                ellipsoid(W - (0, 0.018, 0), (0.032, 0.026, 0.02), seg=14, rings=8)]
        for x in (-0.03, -0.008, 0.014, 0.034):
            palm.append(ellipsoid(W + (x, -0.093, 0.002), (0.0125, 0.014, 0.0125), seg=10, rings=6))
        pieces += palm
        loose.append((join(palm), "clay", "hand-l", "skin"))

        def finger(name, a, long, thick, cuts=(0.46, 0.76), base=1.0):
            """A finger from `a` down: its skin and the weights of its joints."""
            # A thick root gets a round end, not a point.
            ts = ([-0.12, -0.1, -0.06] if base > 1 else [-0.12]) + [0.0, 0.22, 0.42, 0.46, 0.5, 0.73, 0.76, 0.79, 0.93, 1.0]
            rings = []
            for t in ts:
                knuckle = max(math.exp(-((t - c) / 0.05) ** 2) for c in cuts + (0.0,))
                r = thick * (1.0 - 0.26 * max(t, 0)) * (1.0 + 0.09 * knuckle)
                # A thick root, for the ball of the thumb.
                r *= 1.0 + (base - 1.0) * min(1.0, max(0.0, 1.0 - max(t, 0) / 0.42)) ** 1.5
                if t < 0:
                    r *= math.sqrt(max(0.04, 1 - (t / 0.125) ** 2))
                if t > 0.9:
                    r *= max(0.12, math.sqrt(max(0.0, 1 - ((t - 0.9) / 0.1) ** 2)))
                rings.append((a - (0, long * t, 0), r, r * 0.92))
            piece = tube(rings, sides=10 if base > 1 else 6)
            t = (a[1] - piece.verts[:, 1]) / long
            names = [name] + [f"{name}-{i + 2}" for i in range(len(cuts))]
            w = np.zeros((len(t), len(names)))
            w[:, 0] = 1
            for i, c in enumerate(cuts):
                k = np.clip((t - c) / 0.07 + 0.5, 0, 1)
                w[:, i + 1] = k
                w[:, i] -= k
                w[:, i] = np.clip(w[:, i], 0, 1)
            w = w / w.sum(axis=1, keepdims=True)
            return piece, names, w, [a] + [a - (0, long * c, 0) for c in cuts] + [a - (0, long, 0)]

        made = []
        for name, x, long, thick, bones in (("index", -0.03, 0.082, 0.0108, "f-index"), ("middle", -0.008, 0.092, 0.0112, "f-middle"), ("ring", 0.014, 0.084, 0.0105, "f-rest"), ("little", 0.034, 0.066, 0.0094, "f-rest")):
            piece, names, w, joints = finger(bones, W + (x, -0.094, 0), long, thick)
            made.append((piece, names, w))
            if name != "little":
                above = "hand-l"
                for n, (h, t) in zip(names, zip(joints[:-1], joints[1:])):
                    rig.bone(n, h, t, above, 0.02, sx)
                    arm_bones.append(n)
                    above = n
        # The thumb starts near the wrist, with a thick ball that joins it to the palm.
        a = W + (-0.03, -0.016, -0.012)
        piece, names, w, joints = finger("thumb", a, 0.1, 0.0128, cuts=(0.62,), base=1.5)
        made.append((piece, names, w))
        above = "hand-l"
        for n, (h, t) in zip(names, zip(joints[:-1], joints[1:])):
            rig.bone(n, h, t, above, 0.02, sx)
            arm_bones.append(n)
            above = n
        for piece, names, w in made:
            pieces.append(piece)
            loose.append((piece, "skinned", (names, w), "cuff-no"))
    for p in pieces:
        p.turn(S, (0, 0, 1), turn)
    skin += arm
    loose.append((cuff, "raw", f"el-{side}", "cuff"))
    rig.turn(arm_bones, S, (0, 0, 1), turn)
# The pieces joined into copies before the arm turned: turn those now.
for piece, kind, bone, rect in loose:
    if kind == "clay":
        sx = -1 if bone == "hand-l" else 1
        piece.turn(np.array((sx * SH[0], SH[1], SH[2])), (0, 0, 1), 45 * sx)
EX, EY = face["eye"][0], face["eye"][1]
for side, sx in (("l", -1), ("r", 1)):
    rig.bone(f"lid-{side}", HEAD + (sx * EX, EY, -0.07), HEAD + (sx * EX, EY, -0.12), "head", 0.02)
MOUTH = HEAD + (0, face["mouth_y"], 0)
rig.bone("mouth", MOUTH + (0, 0, -0.1), MOUTH + (0, 0, -0.14), "head", 0.02)
anchors = []
for i in range(LOCKS):
    side = i - (LOCKS - 1) / 2
    ang = math.radians(side * 15)
    A = np.array((0.08 * math.sin(ang), 1.845 - abs(side) * 0.014, 0.035 + 0.08 * math.cos(ang)))
    anchors.append(A)
    rig.bone(f"lock-{i}", A, A - (0, 0.45, 0), "head", 0.05)
    rig.bone(f"lock-{i}-b", A - (0, 0.45, 0), A - (0, 0.95, 0), f"lock-{i}", 0.05)

# ------------------------------------------------------------ body
# The skin is the donor body, moved onto this rig. The feet stay ours.
def body_shape(co):
    co = slim_neck(co, 1.585, 1.65, 0.042)
    """Keeps the hips inside the skirt and the chest slight."""
    x, y, z = co[:, 0], co[:, 1], co[:, 2]
    k = np.clip((1.2 - y) / 0.12, 0, 1)
    k = k * k * (3 - 2 * k) * (np.abs(x) < 0.3)  # not the arms, which reach down past the waist
    front = np.where((z < -0.085) & (y > 1.28) & (y < 1.54), -0.085 + (z + 0.085) * 0.6, z)
    return np.stack([x * (1 - 0.1 * k), y, front * (1 - 0.3 * k)], axis=1)
def bone_ends(n):
    b = rig.get(n)
    return (b[1], b[2])
body = donor_body("body",
    heights={"Hips": (0.92, 1.05), "Spine": (1.05, 1.18), "Spine2": (1.18, 1.35), "Spine3": (1.35, 1.56), "Neck": (1.56, 1.6), "Neck2": (1.6, 1.66), "Head": (1.66, 1.84)},
    limbs={"upper_arm": {"L": bone_ends("sh-l"), "R": bone_ends("sh-r")}, "forearm": {"L": bone_ends("el-l"), "R": bone_ends("el-r")},
           "thigh": {"L": bone_ends("leg-l"), "R": bone_ends("leg-r")}, "shin": {"L": bone_ends("knee-l"), "R": bone_ends("knee-r")}},
    groups={"Hips": "hips", "Spine": "spine", "Spine2": ("spine", "chest", 1.26, 1.34), "Spine3": "chest", "breast": "chest", "shoulder": "col-{}", "Neck": "neck", "Neck2": "neck", "Head": "head",
            "upper_arm": "sh-{}", "forearm": "el-{}", "hand": "hand-{}", "thigh": "leg-{}", "shin": "knee-{}", "foot": "knee-{}", "toe": "knee-{}"},
    wide=0.92, deep=1.0, arm=0.82, leg=0.95, shape=body_shape, thin=2800, where=lambda p: p[1] < 0.95)
uv_by(body, lambda c, n, p, st: at.uv("skin", 0.5, 0.5))
def cloth_uv(c, n, p, st):
    return at.uv("front" if n[2] < 0 else "back", (p[0] - FX0) / (FX1 - FX0), (p[1] - FY0) / (FY1 - FY0))
# Under the bodice, and a little way out from its edge, the skin stays with the chest when an arm moves.
# Not on top of the shoulders: the straps go with the collar and the arm there.
stays(body, ("sh-l", "sh-r", "el-l", "el-r"), "chest", lambda p: float(max(np.clip(0.2 - 0.8 * dress(p[0], p[1], p[2] < 0) / 0.05, 0.2, 1.0), np.clip((p[1] - 1.42) / 0.05, 0, 1))))
# The bodice and the belt are cut from the skin, so they fit it and bend with it.
bodice = shell("bodice", body, lambda p, n: min(dress(p[0], p[1], n[2] < 0), p[1] - 1.13), lift=0.004)
band = shell("belt", body, lambda p, n: min(belt(p[0], p[1], n[2] < 0), 0.25 - abs(p[0])), lift=0.009)
for ob in (bodice, band):
    uv_by(ob, cloth_uv)
    parts.append(ob)
for sx, side in ((-1, "l"), (1, "r")):
    foot = clay(f"foot-{side}", [ellipsoid((sx * 0.075, 0.04, -0.075), (0.045, 0.04, 0.125))], voxel=0.006, smooth=4, faces=150, mirror=False)
    uv_by(foot, lambda c, n, p, st: at.uv("skin", 0.5, 0.5))
    rigid(foot, f"knee-{side}")
    parts.append(foot)
parts.append(body)
for i, (piece, kind, bone, rect) in enumerate(loose):
    if kind == "skinned":
        ob = to_object(f"finger-{i}", piece)
        uv_by(ob, lambda c, n, p, st: at.uv("skin", 0.5, 0.5))
        bind(ob, bone[0], bone[1])
    else:
        ob = clay(bone + "-" + rect, [piece], voxel=0.0025, smooth=5, faces=300, mirror=False) if kind == "clay" else to_object(bone + "-" + rect, piece)
        uv_by(ob, lambda c, n, p, st, rect=rect: at.uv(rect, 0.5, st[1] if rect == "cuff" else 0.5))
        rigid(ob, bone)
    parts.append(ob)

# ------------------------------------------------------------ head
uv_by(head, lambda c, n, p, st: at.uv("face", 0.5 + (p[0] - HEAD[0]) / SPAN, 0.5 + (p[1] - HEAD[1]) / SPAN) if c[2] < 0.035 else at.uv("skin", 0.5, 0.5))
rigid(head, "head")
parts.append(head)
for side, sx in (("l", -1), ("r", 1)):
    ball, cen, radii = eyeball(marks, sx)
    eye = to_object(f"eye-{side}", ball)
    uv_by(eye, lambda c0, n, p, st, cen=cen, radii=radii: at.uv("eye", 0.5 + (p[0] - cen[0]) / (2 * radii[0]), 0.5 + (p[1] - cen[1]) / (2 * radii[1]), pad=0.004))
    rigid(eye, "head")
    parts.append(eye)
    lid = to_object(f"lid-{side}", lid_patch(marks, sx, cen, radii))
    uv_by(lid, lambda c0, n, p, st: at.uv("lid", st[0], st[1]))
    rigid(lid, f"lid-{side}")
    parts.append(lid)

# The parted lips: a small patch on the mouth, which the game scales away when it is shut.
lips = to_object("mouth", skin_patch(head, (MOUTH[0], MOUTH[1]), 0.0105, 0.005, rings=3, seg=12))
uv_by(lips, lambda c0, n, p, st: at.uv("mouth", st[0], st[1], pad=0.004))
rigid(lips, "mouth")
parts.append(lips)

# ------------------------------------------------------------ hair
def hp(x, y, z):
    return HEAD + (x * HW, y * HH, z * HD)
cap = [ellipsoid(hp(0, 0.08, 0.06), (0.5 * HW + 0.01, 0.43 * HH + 0.018, 0.5 * HD + 0.021), seg=28, rings=16),
       ellipsoid(hp(0, 0.2, 0.3), (0.4 * HW, 0.36 * HH, 0.36 * HD))]
cut = [ellipsoid(hp(0, -0.26, -0.66), (0.8 * HW, 0.6 * HH, 0.75 * HD), seg=28, rings=16)]
cut += [ellipsoid(hp(sx * 0.52, -0.08, -0.46), (0.3 * HW, 0.4 * HH, 0.36 * HD), seg=20, rings=12) for sx in (-1, 1)]
capob = clay("cap", cap, voxel=0.004, smooth=4, faces=450, cut=cut)
def hair_uv(c, n, p, st):
    a = abs(math.atan2(p[0], p[2] + 0.02)) / math.pi
    return at.uv("hair", a * 0.8 + 0.1, (p[1] - 1.55) / 0.4)
uv_by(capob, hair_uv)
rigid(capob, "head")
parts.append(capob)
for i, A in enumerate(anchors):
    rings = [(A + (0, 0.03, -0.01), 0.016, 0.016), (A - (0, 0.05, 0), 0.034, 0.03), (A - (0, 0.4, 0), 0.04, 0.036), (A - (0, 0.8, 0), 0.036, 0.033), (A - (0, 0.9, 0), 0.03, 0.028), (A - (0, 0.97, 0), 0.008, 0.008)]
    # More rings so the lock bends smoothly.
    fine = []
    for (c0, a0, b0), (c1, a1, b1) in zip(rings[:-1], rings[1:]):
        for t in (0, 0.5):
            fine.append((c0 + (c1 - c0) * t, a0 + (a1 - a0) * t, b0 + (b1 - b0) * t))
    fine.append(rings[-1])
    piece = tube(fine, sides=6)
    ys = piece.verts[:, 1].copy()
    ob = to_object(f"lock-{i}", piece)
    uv_by(ob, lambda c, n, p, st, A=A: at.uv("lock", st[0], 1 - (A[1] + 0.03 - p[1]) / 1.0, pad=0.004))
    k = np.clip((A[1] - ys - 0.33) / 0.24, 0, 1)
    bind(ob, [f"lock-{i}", f"lock-{i}-b"], np.stack([1 - k, k], axis=1))
    parts.append(ob)

# ------------------------------------------------------------ the skirt
n = 12
rings = []
# The top of the skirt lies on the waist, under the belt, then it flares.
for y in (1.175, 1.14, 1.1):
    half, z0, z1 = girth(body, y)
    rings.append(((0, y, (z0 + z1) / 2), half + 0.006, (z1 - z0) / 2 + 0.006))
for k in range(n):
    t = k / (n - 1)
    half, z0, z1 = girth(body, max(1.05 - 0.93 * t, 0.95))
    rings.append(((0, 1.05 - 0.93 * t, (z0 + z1) / 2 * (1 - t) + 0.012 * t), max(half + 0.01, 0.15 + 0.118 * t ** 0.9), max((z1 - z0) / 2 + 0.01, 0.105 + 0.133 * t ** 0.9)))
vob = to_object("skirt", tube(rings, sides=40, shape=lambda k, s: 1 + min(1, max(0, k - 2) / 5) * (0.04 * math.cos(2 * math.pi * 10 * s) + 0.022 * math.cos(2 * math.pi * 23 * s + 1.3) + 0.03 * math.cos(2 * math.pi * 3 * s + 0.7))))
uv_by(vob, lambda c, n, p, st: at.uv("veil", st[0], 1 - st[1], pad=0.004))
# The waist follows the spine and the hips; below it the strips of the skirt swing.
skirt_bones(rig, 1.0, 0.56, 0.12, (0.13, 0.2, 0.27))
co = coords(vob)
names, w = skirt_weights(co, 1.02, 0.56)
k = np.clip((co[:, 1] - 1.06) / 0.1, 0, 1)
w = np.concatenate([(w[:, 0] * (1 - k))[:, None], (w[:, 0] * k)[:, None], w[:, 1:]], axis=1)
bind(vob, ["hips", "spine"] + names[1:], w)
parts.append(vob)

# The skin under the bodice is never seen. This comes last: the skirt is fitted to the whole skin.
hide_under(body, lambda p, n: min(dress(p[0], p[1], n[2] < 0), p[1] - 1.13), margin=0.05)
arm = rig.build()
ob = finish("maiden", parts, arm, mat, args[0], limit=12000)
if len(args) > 1:
    d = args[1]
    hide = {"lid-l": 0.02, "lid-r": 0.02}
    pose(arm, scales=hide)
    preview(f"{d}/maiden-strap-bind.png", (0.3, 2.1, 0.25), (0.1, 1.5, 0))
    pose(arm, turns={"head": ((1, 0, 0), 30)}, scales=hide)
    preview(f"{d}/maiden-neck.png", (-0.6, 1.7, -0.45), (0, 1.68, 0))
    pose(arm, scales=hide)
    preview(f"{d}/maiden-front.png", (0, 1.1, -4.2), (0, 0.95, 0))
    preview(f"{d}/maiden-face.png", (0.0, 1.75, -0.42), (0, 1.74, 0))
    preview(f"{d}/maiden-back.png", (-1.5, 1.5, 3.2), (0, 1.0, 0))
    preview(f"{d}/maiden-side.png", (-0.7, 1.78, -0.25), (0, 1.74, 0))
    pose(arm, turns={"hand-l": ((1, 0, 0), -80), "f-middle": ((1, 0, 0), 40), "f-middle-2": ((1, 0, 0), 45), "f-middle-3": ((1, 0, 0), 25), "f-rest": ((1, 0, 0), 50), "f-rest-2": ((1, 0, 0), 50)}, scales=hide)
    preview(f"{d}/maiden-hand.png", (-0.95, 1.05, -0.4), (-0.69, 1.01, 0))
    for tag, deg in (("t", 45), ("high", 90)):
        pose(arm, turns={"sh-l": ((0, 0, 1), -deg), "sh-r": ((0, 0, 1), deg)}, scales=hide)
        preview(f"{d}/maiden-{tag}-front.png", (0, 1.45, -1.7), (0, 1.42, 0))
        preview(f"{d}/maiden-{tag}-back.png", (0.25, 1.55, 1.7), (0, 1.42, 0))
    pose(arm, turns={"sh-l": ((0, 0, 1), 45), "sh-r": ((0, 0, 1), -45), "head": ((0, 1, 0), 30)})
    preview(f"{d}/maiden-pose.png", (-1.4, 1.4, -3.0), (0, 1.0, 0))
    pose(arm, turns={"sh-l": ((0, 0, 1), 30), "sh-r": ((0, 0, 1), -30)}, scales=hide)
    preview(f"{d}/maiden-dbg.png", (0, 1.1, -4.2), (0, 0.95, 0), lens=80)
    preview(f"{d}/maiden-torso.png", (0.0, 1.42, -1.25), (0, 1.38, 0))
    preview(f"{d}/maiden-strap.png", (0.25, 1.85, -0.45), (0.1, 1.5, 0))
    preview(f"{d}/maiden-strap-top.png", (0.3, 2.1, 0.25), (0.1, 1.5, 0))
    preview(f"{d}/maiden-torso-side.png", (-1.0, 1.45, -0.75), (0, 1.38, 0))
    preview(f"{d}/maiden-torso-back.png", (0.7, 1.5, 1.1), (0, 1.38, 0))
    pose(arm, turns={"sh-l": ((0, 0, 1), -70), "sh-r": ((0, 0, 1), 60), "el-r": ((1, 0, 0), 80)}, scales=hide)
    preview(f"{d}/maiden-up.png", (-0.5, 1.5, -1.9), (0, 1.5, 0))
    pose(arm)
    preview(f"{d}/maiden-shut.png", (-0.25, 1.75, -0.7), (0, 1.74, 0))
